//! Visor de PDF con PDFium: apertura, renderizado de paginas y miniaturas.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use pdfium_render::prelude::{PdfColor, PdfDocument, PdfPageRenderRotation, PdfRenderConfig, Pdfium};
use crate::{tr, trf};

pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 4.0;
const PASO_ZOOM: f32 = 1.2;
const ANCHO_MAX_TEXTO: f32 = 3200.0;

static PDFIUM: OnceLock<Result<&'static Pdfium, String>> = OnceLock::new();

/// Carga PDFium una sola vez por proceso. La biblioteca queda viva toda la app.
pub fn pdfium() -> Result<&'static Pdfium, String> {
    PDFIUM.get_or_init(iniciar).clone()
}

fn iniciar() -> Result<&'static Pdfium, String> {
    let dll = buscar_dll()
        .ok_or_else(|| trf!("No se encontró pdfium.dll junto a la aplicación.", "pdfium.dll was not found next to the application."))?;
    let bindings = Pdfium::bind_to_library(&dll)
        .map_err(|e| trf!("No se pudo cargar PDFium: {e}", "Could not load PDFium: {e}"))?;
    Ok(Box::leak(Box::new(Pdfium::new(bindings))))
}

/// Busca pdfium.dll junto al ejecutable y, en desarrollo, en la carpeta del proyecto.
fn buscar_dll() -> Option<PathBuf> {
    let mut candidatos: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidatos.push(dir.join("pdfium.dll"));
        candidatos.push(dir.join("assets").join("pdfium").join("pdfium.dll"));
    }
    candidatos.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("pdfium")
            .join("pdfium.dll"),
    );
    candidatos.into_iter().find(|ruta| ruta.is_file())
}

struct TexturaPagina {
    indice: usize,
    ancho_px: u32,
    textura: TextureHandle,
}

/// Línea de texto original de una página del PDF.
#[derive(Clone, Debug)]
pub struct LineaTexto {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    /// Tamano de fuente de la linea en puntos.
    pub tamano: f32,
    pub texto: String,
}

/// Documento PDF abierto en el visor.
pub struct Visor {
    documento: PdfDocument<'static>,
    /// Bytes originales del archivo, para escribir el PDF editado.
    pub bytes: Vec<u8>,
    /// Ruta absoluta del archivo abierto, para Guardar encima de él.
    pub ruta: PathBuf,
    pub nombre: String,
    pub tamano: u64,
    pub paginas: usize,
    pub pagina: usize,
    /// Factor de zoom manual. Si `ajustar` es verdadero, se calcula para caber en la ventana.
    pub zoom: f32,
    pub ajustar: bool,
    cache: Option<TexturaPagina>,
    miniaturas: HashMap<usize, TextureHandle>,
}

impl Visor {
    pub fn abrir(ruta: &Path) -> Result<Self, String> {
        let pdfium = pdfium()?;
        let documento = pdfium
            .load_pdf_from_file(ruta, None)
            .map_err(|_| trf!("No se pudo abrir el PDF. Puede estar dañado o protegido con contraseña.", "Could not open the PDF. It may be damaged or password-protected."))?;
        let paginas = documento.pages().len().max(0) as usize;
        if paginas == 0 {
            return Err(trf!("El PDF no tiene páginas.", "The PDF has no pages."));
        }
        let bytes = std::fs::read(ruta)
            .map_err(|e| trf!("No se pudo leer el archivo: {e}", "Could not read the file: {e}"))?;
        let tamano = bytes.len() as u64;
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr!("documento.pdf", "document.pdf").to_owned());
        Ok(Self {
            documento,
            bytes,
            ruta: std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf()),
            nombre,
            tamano,
            paginas,
            pagina: 0,
            zoom: 1.0,
            ajustar: true,
            cache: None,
            miniaturas: HashMap::new(),
        })
    }

    /// Ancho y alto de una página en puntos (1 punto = 1/72 de pulgada), ya con su rotación.
    pub fn dimensiones(&self, indice: usize) -> Result<(f32, f32), String> {
        let pagina = self
            .documento
            .pages()
            .get(indice as i32)
            .map_err(|e| trf!("No se pudo leer la página {}: {e}", "Could not read page {}: {e}", indice + 1))?;
        Ok((
            pagina.width().value.max(1.0),
            pagina.height().value.max(1.0),
        ))
    }

    fn renderizar(&self, indice: usize, ancho_px: u32) -> Result<ColorImage, String> {
        let pagina = self
            .documento
            .pages()
            .get(indice as i32)
            .map_err(|e| trf!("No se pudo leer la página {}: {e}", "Could not read page {}: {e}", indice + 1))?;
        let config = PdfRenderConfig::new()
            .set_target_width(ancho_px as i32)
            .set_clear_color(PdfColor::WHITE);
        let bitmap = pagina
            .render_with_config(&config)
            .map_err(|e| trf!("No se pudo dibujar la página {}: {e}", "Could not draw page {}: {e}", indice + 1))?;
        let imagen = bitmap
            .as_image()
            .map_err(|e| trf!("No se pudo dibujar la página {}: {e}", "Could not draw page {}: {e}", indice + 1))?;
        let rgba = imagen.into_rgba8();
        let (ancho, alto) = rgba.dimensions();
        Ok(ColorImage::from_rgba_unmultiplied(
            [ancho as usize, alto as usize],
            rgba.as_raw(),
        ))
    }

    /// Devuelve la textura de la página, renderizando solo si cambió la página o el tamaño.
    pub fn textura(
        &mut self,
        ctx: &Context,
        indice: usize,
        ancho_deseado: u32,
    ) -> Result<TextureId, String> {
        let ancho_deseado = ancho_deseado.clamp(48, ANCHO_MAX_TEXTO as u32);
        let hay_que_renderizar = match &self.cache {
            Some(c) => {
                c.indice != indice
                    || (c.ancho_px as i64 - ancho_deseado as i64).abs()
                        > (ancho_deseado as i64 / 40).max(1)
            }
            None => true,
        };
        if hay_que_renderizar {
            let imagen = self.renderizar(indice, ancho_deseado)?;
            let (ancho_real, alto_real) = (imagen.resolution()[0] as u32, imagen.resolution()[1] as u32);
            let textura = ctx.load_texture(
                format!("pagina-{indice}-{ancho_real}x{alto_real}"),
                imagen,
                TextureOptions::LINEAR,
            );
            self.cache = Some(TexturaPagina {
                indice,
                ancho_px: ancho_real,
                textura,
            });
        }
        Ok(self.cache.as_ref().expect("la textura se acaba de crear").textura.id())
    }

    /// Líneas de texto originales de una página, con su caja en puntos PDF.
    pub fn lineas_texto(&self, indice: usize) -> Vec<LineaTexto> {
        let Ok(pagina) = self.documento.pages().get(indice as i32) else {
            return Vec::new();
        };
        let Ok(texto) = pagina.text() else {
            return Vec::new();
        };
        let rotacion = match pagina.rotation() {
            Ok(PdfPageRenderRotation::Degrees90) => 90,
            Ok(PdfPageRenderRotation::Degrees180) => 180,
            Ok(PdfPageRenderRotation::Degrees270) => 270,
            _ => 0,
        };
        let (ancho_visible, alto_visible) = (pagina.width().value, pagina.height().value);
        let (ancho_pagina, alto_pagina) = if rotacion == 90 || rotacion == 270 {
            (alto_visible, ancho_visible)
        } else {
            (ancho_visible, alto_visible)
        };
        let mut lineas = Vec::new();
        for segmento in texto.segments().iter() {
            let contenido = segmento.text().trim().to_owned();
            if contenido.is_empty() {
                continue;
            }
            let r = segmento.bounds();
            let (x, y, ancho, alto) = (
                r.left().value,
                r.bottom().value,
                r.width().value,
                r.height().value,
            );
            if ancho < 1.0 || alto < 1.0 {
                continue;
            }
            let (x, y, ancho, alto) =
                rect_visible(x, y, ancho, alto, rotacion, ancho_pagina, alto_pagina);
            // Tamano de fuente real de la linea, si PDFium lo conoce.
            let tamano = segmento
                .chars()
                .ok()
                .and_then(|chars| chars.first().ok())
                .and_then(|c| {
                    c.text_object()
                        .ok()
                        .map(|obj| obj.unscaled_font_size().value)
                })
                .filter(|t| *t > 0.5)
                .unwrap_or(alto * 0.85);
            lineas.push(LineaTexto {
                x,
                y,
                ancho,
                alto,
                tamano,
                texto: contenido,
            });
        }
        lineas
    }

    /// Textura pequeña de una página para el panel de miniaturas.
    pub fn miniatura(&mut self, ctx: &Context, indice: usize, ancho_px: u32) -> Option<(TextureId, [usize; 2])> {
        if !self.miniaturas.contains_key(&indice) {
            let imagen = self.renderizar(indice, ancho_px.max(40)).ok()?;
            let textura = ctx.load_texture(
                format!("miniatura-{indice}"),
                imagen,
                TextureOptions::LINEAR,
            );
            self.miniaturas.insert(indice, textura);
        }
        let textura = self.miniaturas.get(&indice)?;
        Some((textura.id(), textura.resolution()))
    }

    pub fn ir_a(&mut self, indice: usize) {
        self.pagina = indice.min(self.paginas.saturating_sub(1));
    }

    pub fn anterior(&mut self) {
        self.ir_a(self.pagina.saturating_sub(1));
    }

    pub fn siguiente(&mut self) {
        self.ir_a(self.pagina.saturating_add(1));
    }

    pub fn acercar(&mut self) {
        let base = if self.ajustar { self.zoom.max(ZOOM_MIN) } else { self.zoom };
        self.zoom = (base * PASO_ZOOM).clamp(ZOOM_MIN, ZOOM_MAX);
        self.ajustar = false;
    }

    pub fn alejar(&mut self) {
        let base = if self.ajustar { self.zoom.max(ZOOM_MIN) } else { self.zoom };
        self.zoom = (base / PASO_ZOOM).clamp(ZOOM_MIN, ZOOM_MAX);
        self.ajustar = false;
    }

    pub fn zoom_real(&mut self) {
        self.zoom = 1.0;
        self.ajustar = false;
    }

    pub fn ajustar_a_ventana(&mut self) {
        self.ajustar = true;
    }

    pub fn porcentaje(&self) -> u32 {
        (self.zoom * 100.0).round().max(1.0) as u32
    }
}

/// Pasa una caja de coordenadas del PDF (sin girar) a las coordenadas de la pagina tal como se ve.
fn rect_visible(
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
    rotacion: i32,
    ancho_pagina: f32,
    alto_pagina: f32,
) -> (f32, f32, f32, f32) {
    match rotacion {
        90 => (y, ancho_pagina - (x + ancho), alto, ancho),
        180 => (
            ancho_pagina - (x + ancho),
            alto_pagina - (y + alto),
            ancho,
            alto,
        ),
        270 => (alto_pagina - (y + alto), x, alto, ancho),
        _ => (x, y, ancho, alto),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pdf_de_prueba() -> Vec<u8> {
        let contenido = "0 0 1 rg 10 10 100 50 re f\n";
        let objetos = [
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_owned(),
            "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_owned(),
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>\nendobj\n".to_owned(),
            format!(
                "4 0 obj\n<< /Length {} >>\nstream\n{contenido}endstream\nendobj\n",
                contenido.len()
            ),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut posiciones = Vec::new();
        for objeto in &objetos {
            posiciones.push(pdf.len());
            pdf.extend_from_slice(objeto.as_bytes());
        }
        let inicio_xref = pdf.len();
        pdf.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", posiciones.len() + 1).as_bytes(),
        );
        for pos in &posiciones {
            pdf.extend_from_slice(format!("{pos:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{inicio_xref}\n%%EOF\n",
                posiciones.len() + 1
            )
            .as_bytes(),
        );
        pdf
    }

    #[test]
    fn abre_y_dibuja_un_pdf() {
        let ruta = std::env::temp_dir().join("editpdf-prueba-visor.pdf");
        std::fs::write(&ruta, pdf_de_prueba()).expect("escribir el PDF de prueba");
        let ctx = Context::default();

        let mut visor = Visor::abrir(&ruta).expect("abrir el PDF de prueba");
        assert_eq!(visor.paginas, 1);
        assert_eq!(visor.dimensiones(0).expect("dimensiones"), (200.0, 100.0));

        let textura = visor.textura(&ctx, 0, 400).expect("renderizar la pagina");
        assert_ne!(textura, TextureId::default());
        let miniatura = visor.miniatura(&ctx, 0, 100).expect("miniatura");
        assert_ne!(miniatura.0, TextureId::default());

        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn lee_el_tamano_de_fuente_de_la_linea() {
        let contenido = "BT /F1 24 Tf 72 760 Td (Hola) Tj ET\n";
        let objetos = [
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_owned(),
            "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_owned(),
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n".to_owned(),
            format!(
                "4 0 obj\n<< /Length {} >>\nstream\n{contenido}endstream\nendobj\n",
                contenido.len()
            ),
            "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_owned(),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut posiciones = Vec::new();
        for objeto in &objetos {
            posiciones.push(pdf.len());
            pdf.extend_from_slice(objeto.as_bytes());
        }
        let inicio_xref = pdf.len();
        pdf.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", posiciones.len() + 1).as_bytes(),
        );
        for pos in &posiciones {
            pdf.extend_from_slice(format!("{pos:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{inicio_xref}\n%%EOF\n",
                posiciones.len() + 1
            )
            .as_bytes(),
        );

        let ruta = std::env::temp_dir().join("editpdf-prueba-tamano.pdf");
        std::fs::write(&ruta, pdf).expect("escribir");
        let visor = Visor::abrir(&ruta).expect("abrir");
        let lineas = visor.lineas_texto(0);
        assert!(!lineas.is_empty());
        assert_eq!(lineas[0].texto, "Hola");
        assert!(
            (lineas[0].tamano - 24.0).abs() < 0.5,
            "el tamano debe ser 24 pt, es {}",
            lineas[0].tamano
        );
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn caja_visible_para_cada_rotacion() {
        assert_eq!(rect_visible(30.0, 150.0, 20.0, 10.0, 0, 300.0, 200.0), (30.0, 150.0, 20.0, 10.0));
        assert_eq!(rect_visible(30.0, 150.0, 20.0, 10.0, 90, 300.0, 200.0), (150.0, 250.0, 10.0, 20.0));
        assert_eq!(rect_visible(30.0, 150.0, 20.0, 10.0, 180, 300.0, 200.0), (250.0, 40.0, 20.0, 10.0));
        assert_eq!(rect_visible(30.0, 150.0, 20.0, 10.0, 270, 300.0, 200.0), (40.0, 30.0, 10.0, 20.0));
    }

    #[test]
    fn lineas_en_pagina_girada_usan_coordenadas_visibles() {
        use lopdf::{Dictionary, Document, Object, Stream, dictionary};
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
        });
        let contenido = "BT /F1 12 Tf 1 0 0 1 30 150 Tm (Hola) Tj ET\n";
        let contenido_id = doc.add_object(Stream::new(Dictionary::new(), contenido.as_bytes().to_vec()));
        let recursos_id = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font_id } });
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => contenido_id,
            "Resources" => recursos_id, "MediaBox" => vec![0.into(), 0.into(), 300.into(), 200.into()],
            "Rotate" => Object::Integer(90),
        });
        doc.objects.insert(pages_id, Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
        }));
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("guardar");
        let ruta = std::env::temp_dir().join("editpdf-prueba-girada.pdf");
        std::fs::write(&ruta, &bytes).expect("escribir");
        let visor = Visor::abrir(&ruta).expect("abrir");
        assert_eq!(visor.dimensiones(0).expect("dims"), (200.0, 300.0));
        let lineas = visor.lineas_texto(0);
        assert_eq!(lineas.len(), 1);
        let l = &lineas[0];
        assert_eq!(l.texto, "Hola");
        // Texto horizontal en el contenido, girado 90 grados: caja vertical a la derecha.
        assert!((l.x - 149.868).abs() < 0.5, "x inesperada: {}", l.x);
        assert!((l.y - 245.832).abs() < 0.5, "y inesperada: {}", l.y);
        assert!((l.ancho - 8.724).abs() < 0.5, "ancho inesperado: {}", l.ancho);
        assert!((l.alto - 23.208).abs() < 0.5, "alto inesperado: {}", l.alto);
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn zoom_y_navegacion() {
        let ruta = std::env::temp_dir().join("editpdf-prueba-visor-zoom.pdf");
        std::fs::write(&ruta, pdf_de_prueba()).expect("escribir el PDF de prueba");
        let mut visor = Visor::abrir(&ruta).expect("abrir el PDF de prueba");

        assert!(visor.ajustar);
        visor.zoom_real();
        assert!(!visor.ajustar);
        assert_eq!(visor.porcentaje(), 100);

        visor.acercar();
        assert!(visor.zoom > 1.0);
        visor.alejar();
        visor.alejar();
        assert!(visor.zoom < 1.0);
        assert_eq!(visor.zoom, visor.zoom.clamp(ZOOM_MIN, ZOOM_MAX));

        visor.ajustar_a_ventana();
        assert!(visor.ajustar);

        visor.siguiente();
        assert_eq!(visor.pagina, 0);
        visor.ir_a(99);
        assert_eq!(visor.pagina, 0);

        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn pdfium_se_carga_desde_la_carpeta_del_proyecto() {
        assert!(pdfium().is_ok(), "pdfium.dll debe cargarse desde assets/pdfium");
    }
}
