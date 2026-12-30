//! Herramientas de conversion: imagenes a PDF, PDF a imagenes y comprimir PDF.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, imageops::FilterType};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use pdfium_render::prelude::{PdfColor, PdfRenderConfig};

use crate::guardar::stream_imagen;
use crate::visor::pdfium;
use crate::trf;

/// Tamano de hoja para el PDF que se crea a partir de imagenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hoja {
    /// A4 vertical u horizontal segun la imagen, con margen y centrada.
    A4,
    /// La hoja mide lo mismo que la imagen (1 px = 0,75 pt, como a 96 ppp).
    Imagen,
}

/// Formato de salida al convertir un PDF en imagenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatoImagen {
    Png,
    Jpg,
}

impl FormatoImagen {
    pub fn extension(self) -> &'static str {
        match self {
            FormatoImagen::Png => "png",
            FormatoImagen::Jpg => "jpg",
        }
    }
}

const MARGEN_A4: f32 = 24.0;

/// Crea un PDF con una imagen por pagina. `imagenes` son los bytes de cada archivo (PNG, JPEG...).
pub fn imagenes_a_pdf(imagenes: &[Vec<u8>], hoja: Hoja) -> Result<Vec<u8>, String> {
    if imagenes.is_empty() {
        return Err(trf!("Elige al menos una imagen.", "Choose at least one image."));
    }
    let mut doc = Document::with_version("1.4");
    let pages_id = doc.new_object_id();
    let catalog_id = doc.new_object_id();
    let mut hijos: Vec<Object> = Vec::with_capacity(imagenes.len());

    for (indice, bytes) in imagenes.iter().enumerate() {
        let imagen = image::load_from_memory(bytes)
            .map_err(|e| trf!("No se pudo leer la imagen {}: {e}", "Could not read image {}: {e}", indice + 1))?
            .into_rgba8();
        let (ancho_px, alto_px) = imagen.dimensions();
        if ancho_px == 0 || alto_px == 0 {
            return Err(trf!("La imagen {} está vacía.", "Image {} is empty.", indice + 1));
        }
        let img_id = doc.add_object(stream_imagen(ancho_px, alto_px, imagen.as_raw()));
        let (w, h) = (ancho_px as f32, alto_px as f32);
        let (ancho_hoja, alto_hoja, x, y, dw, dh) = match hoja {
            Hoja::Imagen => {
                let dw = w * 0.75;
                let dh = h * 0.75;
                (dw, dh, 0.0, 0.0, dw, dh)
            }
            Hoja::A4 => {
                let (pw, ph) = if w > h { (842.0, 595.0) } else { (595.0, 842.0) };
                let disponible_w = (pw - 2.0 * MARGEN_A4).max(1.0);
                let disponible_h = (ph - 2.0 * MARGEN_A4).max(1.0);
                let escala = (disponible_w / w).min(disponible_h / h);
                let (dw, dh) = (w * escala, h * escala);
                (pw, ph, (pw - dw) / 2.0, (ph - dh) / 2.0, dw, dh)
            }
        };
        let contenido = format!("q {dw:.2} 0 0 {dh:.2} {x:.2} {y:.2} cm /Im0 Do Q\n");
        let contenido_id = doc.add_object(Stream::new(Dictionary::new(), contenido.into_bytes()));
        let mut xobjetos = Dictionary::new();
        xobjetos.set("Im0", Object::Reference(img_id));
        let mut recursos = Dictionary::new();
        recursos.set("XObject", Object::Dictionary(xobjetos));
        let recursos_id = doc.add_object(recursos);
        let page_id = doc.add_object(lopdf_diccionario_pagina(
            pages_id,
            recursos_id,
            contenido_id,
            ancho_hoja,
            alto_hoja,
        ));
        hijos.push(Object::Reference(page_id));
    }

    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Kids", Object::Array(hijos));
    pages.set("Count", Object::Integer(imagenes.len() as i64));
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    doc.objects.insert(catalog_id, Object::Dictionary(catalog));
    doc.trailer.set("Root", catalog_id);

    let mut salida = Vec::new();
    doc.save_to(&mut salida)
        .map_err(|e| trf!("No se pudo escribir el PDF: {e}", "Could not write the PDF: {e}"))?;
    Ok(salida)
}

fn lopdf_diccionario_pagina(
    pages_id: ObjectId,
    recursos_id: ObjectId,
    contenido_id: ObjectId,
    ancho: f32,
    alto: f32,
) -> Dictionary {
    let mut page = Dictionary::new();
    page.set("Type", Object::Name(b"Page".to_vec()));
    page.set("Parent", Object::Reference(pages_id));
    page.set("MediaBox", Object::Array(caja(ancho, alto)));
    page.set("Resources", Object::Reference(recursos_id));
    page.set("Contents", Object::Reference(contenido_id));
    page
}

fn caja(ancho: f32, alto: f32) -> Vec<Object> {
    vec![
        Object::Real(0.0),
        Object::Real(0.0),
        Object::Real(ancho as f64),
        Object::Real(alto as f64),
    ]
}

/// Dibuja cada pagina del PDF como una imagen PNG o JPG en `carpeta`.
/// `escala` 1.0 = 72 ppp; 2.0 = 144 ppp. Devuelve las rutas escritas.
pub fn pdf_a_imagenes(
    bytes: &[u8],
    formato: FormatoImagen,
    escala: f32,
    carpeta: &Path,
    nombre_base: &str,
) -> Result<Vec<PathBuf>, String> {
    if !carpeta.is_dir() {
        return Err(trf!("La carpeta de salida no existe.", "The output folder does not exist."));
    }
    let pdfium = pdfium()?;
    let documento = pdfium
        .load_pdf_from_byte_vec(bytes.to_vec(), None)
        .map_err(|_| trf!("No se pudo abrir el PDF. Puede estar dañado o protegido con contraseña.", "Could not open the PDF. It may be damaged or password-protected."))?;
    let total = documento.pages().len().max(0) as usize;
    if total == 0 {
        return Err(trf!("El PDF no tiene páginas.", "The PDF has no pages."));
    }
    let escala = escala.clamp(0.25, 6.0);
    let extension = formato.extension();
    let formato_imagen = match formato {
        FormatoImagen::Png => ImageFormat::Png,
        FormatoImagen::Jpg => ImageFormat::Jpeg,
    };
    let mut rutas = Vec::with_capacity(total);
    for indice in 0..total {
        let pagina = documento
            .pages()
            .get(indice as i32)
            .map_err(|e| trf!("No se pudo leer la página {}: {e}", "Could not read page {}: {e}", indice + 1))?;
        let ancho_objetivo = ((pagina.width().value * escala).round() as i32).clamp(16, 12_000);
        let config = PdfRenderConfig::new()
            .set_target_width(ancho_objetivo)
            .set_clear_color(PdfColor::WHITE);
        let mapa = pagina
            .render_with_config(&config)
            .map_err(|e| trf!("No se pudo dibujar la página {}: {e}", "Could not draw page {}: {e}", indice + 1))?;
        let imagen = mapa
            .as_image()
            .map_err(|e| trf!("No se pudo dibujar la página {}: {e}", "Could not draw page {}: {e}", indice + 1))?;
        let ruta = nombre_libre(carpeta, nombre_base, indice + 1, extension);
        imagen
            .save_with_format(&ruta, formato_imagen)
            .map_err(|e| trf!("No se pudo guardar {}: {e}", "Could not save {}: {e}", ruta.display()))?;
        rutas.push(ruta);
    }
    Ok(rutas)
}

/// Busca un nombre que no exista: base-pagina-01.png, base-pagina-01-2.png...
fn nombre_libre(carpeta: &Path, base: &str, numero: usize, extension: &str) -> PathBuf {
    let primero = carpeta.join(format!("{base}-pagina-{numero:02}.{extension}"));
    if !primero.exists() {
        return primero;
    }
    let mut n = 2;
    loop {
        let ruta = carpeta.join(format!("{base}-pagina-{numero:02}-{n}.{extension}"));
        if !ruta.exists() {
            return ruta;
        }
        n += 1;
    }
}

/// Recomprime las imagenes del PDF como JPEG de calidad `calidad` y las reduce si superan
/// `lado_max` pixeles. Las imagenes con mascara de transparencia o formatos raros se dejan igual.
pub fn comprimir_pdf(bytes: &[u8], calidad: u8, lado_max: u32) -> Result<Vec<u8>, String> {
    let mut doc = Document::load_mem(bytes).map_err(|e| trf!("No se pudo leer el PDF: {e}", "Could not read the PDF: {e}"))?;
    let ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    let calidad = calidad.clamp(20, 95);
    let lado_max = lado_max.max(16);

    // Las mascaras (transparencia y recortes) se usan desde otros objetos y no se recomprimen.
    let mut protegidos: HashSet<ObjectId> = HashSet::new();
    for objeto in doc.objects.values() {
        let dict = match objeto {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        if let Ok(Object::Reference(id)) = dict.get(b"SMask") {
            protegidos.insert(*id);
        }
        if let Ok(Object::Reference(id)) = dict.get(b"Mask") {
            protegidos.insert(*id);
        }
    }

    for id in ids {
        if protegidos.contains(&id) {
            continue;
        }
        let Some(Object::Stream(stream)) = doc.objects.get(&id) else {
            continue;
        };
        let Some(nuevo) = recomprimir_imagen(stream, calidad, lado_max) else {
            continue;
        };
        doc.objects.insert(id, Object::Stream(nuevo));
    }

    let mut salida = Vec::new();
    doc.save_to(&mut salida)
        .map_err(|e| trf!("No se pudo escribir el PDF: {e}", "Could not write the PDF: {e}"))?;
    Ok(salida)
}

/// Devuelve el stream recomprimido, o None si no se puede o no merece la pena.
fn recomprimir_imagen(stream: &Stream, calidad: u8, lado_max: u32) -> Option<Stream> {
    let dict = &stream.dict;
    let nombre = |clave: &[u8]| -> Option<Vec<u8>> {
        dict.get(clave).ok()?.as_name().ok().map(|n| n.to_vec())
    };
    if nombre(b"Subtype").as_deref() != Some(b"Image") {
        return None;
    }
    // Las mascaras (transparencia, plantillas) no se tocan.
    if dict.has(b"ImageMask") || dict.has(b"SMask") || dict.has(b"Mask") {
        return None;
    }
    if dict.get(b"BitsPerComponent").ok().and_then(|o| o.as_i64().ok()) != Some(8) {
        return None;
    }
    let filtro = nombre(b"Filter");
    let imagen: DynamicImage = match filtro.as_deref() {
        Some(b"DCTDecode") => image::load_from_memory(&stream.content).ok()?,
        Some(b"FlateDecode") | None => {
            let color = nombre(b"ColorSpace")?;
            let ancho = dict.get(b"Width").ok()?.as_i64().ok()?;
            let alto = dict.get(b"Height").ok()?.as_i64().ok()?;
            if ancho <= 0 || alto <= 0 {
                return None;
            }
            let crudo = if filtro.is_some() {
                stream.decompressed_content().ok()?
            } else {
                stream.content.clone()
            };
            let (ancho, alto) = (ancho as u32, alto as u32);
            let pixeles = (ancho as usize) * (alto as usize);
            match color.as_slice() {
                b"DeviceRGB" if crudo.len() == pixeles * 3 => {
                    DynamicImage::ImageRgb8(image::RgbImage::from_raw(ancho, alto, crudo)?)
                }
                b"DeviceGray" if crudo.len() == pixeles => {
                    DynamicImage::ImageLuma8(image::GrayImage::from_raw(ancho, alto, crudo)?)
                }
                _ => return None,
            }
        }
        _ => return None,
    };

    let (mut ancho, mut alto) = (imagen.width(), imagen.height());
    let imagen = if ancho.max(alto) > lado_max {
        let factor = lado_max as f32 / ancho.max(alto) as f32;
        ancho = ((ancho as f32 * factor).round() as u32).max(1);
        alto = ((alto as f32 * factor).round() as u32).max(1);
        imagen.resize(ancho, alto, FilterType::Lanczos3)
    } else {
        imagen
    };
    let rgb = imagen.to_rgb8();
    let mut jpg = Vec::new();
    let mut codificador = JpegEncoder::new_with_quality(&mut jpg, calidad);
    codificador.encode_image(&rgb).ok()?;
    if jpg.len() >= stream.content.len() {
        return None;
    }

    let mut nuevo_dict = Dictionary::new();
    nuevo_dict.set("Type", Object::Name(b"XObject".to_vec()));
    nuevo_dict.set("Subtype", Object::Name(b"Image".to_vec()));
    nuevo_dict.set("Width", Object::Integer(ancho as i64));
    nuevo_dict.set("Height", Object::Integer(alto as i64));
    nuevo_dict.set("ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    nuevo_dict.set("BitsPerComponent", Object::Integer(8));
    nuevo_dict.set("Filter", Object::Name(b"DCTDecode".to_vec()));
    nuevo_dict.set("Length", Object::Integer(jpg.len() as i64));
    Some(Stream::new(nuevo_dict, jpg))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn imagen_png(ancho: u32, alto: u32, color: [u8; 3]) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(ancho, alto, image::Rgb(color));
        let mut bytes = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img)
            .write_to(&mut bytes, ImageFormat::Png)
            .expect("png");
        bytes.into_inner()
    }

    fn imagen_ruidosa(lado: u32) -> Vec<u8> {
        let mut img = image::RgbImage::new(lado, lado);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let v = x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ (x * 31 + y * 17);
            *px = image::Rgb([(v & 255) as u8, ((v >> 8) & 255) as u8, ((v >> 16) & 255) as u8]);
        }
        let mut bytes = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img)
            .write_to(&mut bytes, ImageFormat::Png)
            .expect("png");
        bytes.into_inner()
    }

    #[test]
    fn imagenes_a_pdf_crea_una_pagina_por_imagen() {
        let roja = imagen_png(8, 6, [220, 30, 30]);
        let verde = imagen_png(4, 10, [30, 200, 30]);

        let a4 = imagenes_a_pdf(&[roja.clone(), verde.clone()], Hoja::A4).expect("pdf a4");
        let ruta = std::env::temp_dir().join("editpdf-prueba-imagenes-a4.pdf");
        std::fs::write(&ruta, &a4).expect("escribir");
        let visor = crate::visor::Visor::abrir(&ruta).expect("abrir");
        assert_eq!(visor.paginas, 2);
        // 8x6 es horizontal -> A4 horizontal; 4x10 es vertical -> A4 vertical.
        assert_eq!(visor.dimensiones(0).expect("dim 0"), (842.0, 595.0));
        assert_eq!(visor.dimensiones(1).expect("dim 1"), (595.0, 842.0));
        let _ = std::fs::remove_file(&ruta);

        let ajustado = imagenes_a_pdf(&[roja], Hoja::Imagen).expect("pdf ajustado");
        let ruta = std::env::temp_dir().join("editpdf-prueba-imagenes-ajustado.pdf");
        std::fs::write(&ruta, &ajustado).expect("escribir");
        let visor = crate::visor::Visor::abrir(&ruta).expect("abrir");
        assert_eq!(visor.paginas, 1);
        assert_eq!(visor.dimensiones(0).expect("dim"), (6.0, 4.5));
        let _ = std::fs::remove_file(&ruta);

        assert!(imagenes_a_pdf(&[], Hoja::A4).is_err());
        assert!(imagenes_a_pdf(&[b"no es una imagen".to_vec()], Hoja::A4).is_err());
    }

    #[test]
    fn pdf_a_imagenes_escribe_png_y_jpg() {
        let pdf = imagenes_a_pdf(
            &[imagen_png(40, 30, [10, 80, 200]), imagen_png(30, 40, [200, 120, 10])],
            Hoja::Imagen,
        )
        .expect("pdf");
        let carpeta = std::env::temp_dir().join("editpdf-prueba-pdf-a-imagenes");
        let _ = std::fs::remove_dir_all(&carpeta);
        std::fs::create_dir_all(&carpeta).expect("carpeta");

        let pngs = pdf_a_imagenes(&pdf, FormatoImagen::Png, 1.0, &carpeta, "doc").expect("png");
        assert_eq!(pngs.len(), 2);
        for ruta in &pngs {
            let datos = std::fs::read(ruta).expect("leer");
            assert!(datos.starts_with(&[0x89, b'P', b'N', b'G']), "debe ser PNG");
            assert!(ruta.extension().is_some_and(|e| e == "png"));
        }
        // Una segunda pasada no pisa las imagenes anteriores.
        let otra = pdf_a_imagenes(&pdf, FormatoImagen::Png, 1.0, &carpeta, "doc").expect("png 2");
        assert_ne!(otra[0], pngs[0]);
        assert!(pngs[0].exists() && otra[0].exists());

        let jpgs = pdf_a_imagenes(&pdf, FormatoImagen::Jpg, 2.0, &carpeta, "doc").expect("jpg");
        assert_eq!(jpgs.len(), 2);
        for ruta in &jpgs {
            let datos = std::fs::read(ruta).expect("leer");
            assert!(datos.starts_with(&[0xFF, 0xD8]), "debe ser JPEG");
            assert!(ruta.extension().is_some_and(|e| e == "jpg"));
        }
        let _ = std::fs::remove_dir_all(&carpeta);

        let otra_carpeta = carpeta.join("no-existe");
        assert!(pdf_a_imagenes(&pdf, FormatoImagen::Png, 1.0, &otra_carpeta, "doc").is_err());
    }

    #[test]
    fn comprimir_no_toca_las_mascaras_suaves() {
        use lopdf::{Dictionary, Document, Object, Stream, dictionary};
        let mut doc = Document::with_version("1.4");
        let (ancho, alto) = (200u32, 200u32);
        let mut rgb = Vec::with_capacity((ancho * alto * 3) as usize);
        let mut gris = Vec::with_capacity((ancho * alto) as usize);
        for y in 0..alto {
            for x in 0..ancho {
                let v = x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ (x * 31 + y * 17);
                rgb.push((v & 255) as u8);
                rgb.push(((v >> 8) & 255) as u8);
                rgb.push(((v >> 16) & 255) as u8);
                gris.push((v & 255) as u8);
            }
        }
        let mut mascara = Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => ancho as i64, "Height" => alto as i64,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
        }, gris);
        mascara.compress().expect("comprimir mascara");
        let mascara_id = doc.add_object(mascara);
        let mut imagen = Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => ancho as i64, "Height" => alto as i64,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
            "SMask" => Object::Reference(mascara_id),
        }, rgb);
        imagen.compress().expect("comprimir imagen");
        let imagen_id = doc.add_object(imagen);
        let contenido_id = doc.add_object(Stream::new(Dictionary::new(), b"q 40 0 0 40 10 10 cm /Im0 Do Q\n".to_vec()));
        let recursos_id = doc.add_object(dictionary! { "XObject" => dictionary! { "Im0" => imagen_id } });
        let pages_id = doc.new_object_id();
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => contenido_id,
            "Resources" => recursos_id, "MediaBox" => vec![0.into(), 0.into(), 120.into(), 120.into()],
        });
        doc.objects.insert(pages_id, Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
        }));
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog_id);
        let mut base = Vec::new();
        doc.save_to(&mut base).expect("guardar");

        let comprimido = comprimir_pdf(&base, 30, 20).expect("comprimir");
        let doc = Document::load_mem(&comprimido).expect("leer");
        let mascara = doc.get_object(mascara_id).expect("mascara").as_stream().expect("stream");
        assert_eq!(
            mascara.dict.get(b"ColorSpace").expect("ColorSpace").as_name().expect("nombre"),
            b"DeviceGray",
            "la mascara debe seguir en escala de grises"
        );
        assert_ne!(
            mascara.dict.get(b"Filter").expect("Filter").as_name().expect("filtro"),
            b"DCTDecode",
            "la mascara no debe pasar a JPEG"
        );
        let ruta = std::env::temp_dir().join("editpdf-prueba-smask.pdf");
        std::fs::write(&ruta, &comprimido).expect("escribir");
        let visor = crate::visor::Visor::abrir(&ruta).expect("abrir");
        assert_eq!(visor.paginas, 1);
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn comprimir_reduce_el_pdf_y_conserva_las_paginas() {
        let original = imagenes_a_pdf(&[imagen_ruidosa(240)], Hoja::Imagen).expect("pdf");
        let comprimido = comprimir_pdf(&original, 60, 120).expect("comprimir");
        assert!(
            comprimido.len() < original.len(),
            "comprimido {} vs original {}",
            comprimido.len(),
            original.len()
        );
        let ruta = std::env::temp_dir().join("editpdf-prueba-comprimido.pdf");
        std::fs::write(&ruta, &comprimido).expect("escribir");
        let visor = crate::visor::Visor::abrir(&ruta).expect("abrir");
        assert_eq!(visor.paginas, 1);
        assert_eq!(visor.dimensiones(0).expect("dim"), (180.0, 180.0));

        let doc = Document::load_mem(&comprimido).expect("leer");
        let hay_jpeg = doc.objects.values().any(|o| {
            o.as_stream().is_ok_and(|s| {
                s.dict.get(b"Filter").ok().and_then(|f| f.as_name().ok())
                    == Some(b"DCTDecode".as_slice())
                    && s.dict.get(b"Width").ok().and_then(|w| w.as_i64().ok()) == Some(120)
            })
        });
        assert!(hay_jpeg, "la imagen debe quedar en JPEG de 120 px");
        let _ = std::fs::remove_file(&ruta);
    }
}
