//! Modelo de edicion: elementos colocados sobre las paginas, herramientas, historial y firma.

use std::sync::Arc;

use eframe::egui::{ColorImage, Context, Pos2, TextureHandle, TextureId, TextureOptions};

use crate::{tr, trf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fuente {
    Sans,
    Serif,
    Mono,
    /// Fuente del dispositivo (indice en el registro de fuentes).
    Dispositivo(u32),
}

impl Fuente {
    /// Fuentes estandar que no necesitan archivo en el PDF.
    pub const TODAS: [Fuente; 3] = [Fuente::Sans, Fuente::Serif, Fuente::Mono];

    pub fn nombre(self) -> String {
        match self {
            Fuente::Sans => tr!("Sans (tipo Arial)", "Sans (Arial-like)").to_owned(),
            Fuente::Serif => tr!("Serif (tipo Times)", "Serif (Times-like)").to_owned(),
            Fuente::Mono => tr!("Monoespaciada (tipo Courier)", "Monospace (Courier-like)")
                .to_owned(),
            Fuente::Dispositivo(indice) => crate::fuentes::nombre(indice),
        }
    }

    pub fn es_dispositivo(self) -> bool {
        matches!(self, Fuente::Dispositivo(_))
    }

    /// Nombre base de la fuente estandar en el PDF (no necesita archivo embebido).
    pub fn base_pdf(self, negrita: bool) -> &'static str {
        match (self, negrita) {
            (Fuente::Sans, false) => "Helvetica",
            (Fuente::Sans, true) => "Helvetica-Bold",
            (Fuente::Serif, false) => "Times-Roman",
            (Fuente::Serif, true) => "Times-Bold",
            (Fuente::Mono, false) => "Courier",
            (Fuente::Mono, true) => "Courier-Bold",
            (Fuente::Dispositivo(_), false) => "Helvetica",
            (Fuente::Dispositivo(_), true) => "Helvetica-Bold",
        }
    }
}

/// Recuadro que tapa el texto original de una linea editada.
/// Las coordenadas son relativas al origen del elemento de texto.
#[derive(Clone, Debug, PartialEq)]
pub struct Tapa {
    pub dx: f32,
    pub dy: f32,
    pub ancho: f32,
    pub alto: f32,
    pub color: [u8; 3],
}

/// Imagen RGBA en memoria con su textura para dibujar en pantalla.
#[derive(Clone)]
pub struct Imagen {
    pub ancho_px: u32,
    pub alto_px: u32,
    pub rgba: Arc<Vec<u8>>,
    textura: TextureHandle,
}

impl Imagen {
    pub fn desde_rgba(ctx: &Context, ancho: u32, alto: u32, rgba: Vec<u8>, nombre: &str) -> Self {
        let color = ColorImage::from_rgba_unmultiplied([ancho as usize, alto as usize], &rgba);
        let textura = ctx.load_texture(nombre.to_owned(), color, TextureOptions::LINEAR);
        Self {
            ancho_px: ancho,
            alto_px: alto,
            rgba: Arc::new(rgba),
            textura,
        }
    }

    pub fn desde_bytes(ctx: &Context, bytes: &[u8]) -> Result<Self, String> {
        let imagen = image::load_from_memory(bytes).map_err(|_| {
            trf!(
                "No se pudo leer la imagen. Usa PNG o JPG.",
                "Could not read the image. Use PNG or JPG."
            )
        })?;
        let rgba = imagen.to_rgba8();
        let (ancho, alto) = rgba.dimensions();
        Ok(Self::desde_rgba(
            ctx,
            ancho,
            alto,
            rgba.into_raw(),
            "imagen-elemento",
        ))
    }

    pub fn proporcion(&self) -> f32 {
        self.ancho_px as f32 / self.alto_px.max(1) as f32
    }

    pub fn textura_id(&self) -> TextureId {
        self.textura.id()
    }
}

#[derive(Clone)]
pub enum Contenido {
    Texto {
        texto: String,
        tamano: f32,
        color: [u8; 3],
        fuente: Fuente,
        negrita: bool,
        tapa: Option<Tapa>,
    },
    Imagen {
        imagen: Imagen,
        ancho: f32,
        alto: f32,
    },
}

/// Elemento colocado en una pagina. `x` e `y` son la esquina inferior izquierda
/// (en puntos PDF) o la linea base para el texto.
#[derive(Clone)]
pub struct Elemento {
    pub id: u64,
    pub pagina: usize,
    pub x: f32,
    pub y: f32,
    pub contenido: Contenido,
}

/// Lineas de un texto. Quita el retorno de carro de los saltos de linea de Windows.
pub fn lineas_de_texto(texto: &str) -> Vec<&str> {
    texto
        .split('\n')
        .map(|linea| linea.strip_suffix('\r').unwrap_or(linea))
        .collect()
}

impl Elemento {
    /// Caja envolvente en puntos PDF: (min_x, min_y, max_x, max_y).
    pub fn caja(&self) -> (f32, f32, f32, f32) {
        match &self.contenido {
            Contenido::Texto {
                texto,
                tamano,
                tapa,
                ..
            } => {
                let tamano = tamano.max(1.0);
                let lineas = lineas_de_texto(texto);
                let n = lineas.len().max(1) as f32;
                let ancho = lineas
                    .iter()
                    .map(|l| l.chars().count())
                    .max()
                    .unwrap_or(0) as f32
                    * tamano
                    * 0.52;
                let mut min_x = self.x;
                let mut min_y = self.y - tamano * 0.28;
                let mut max_x = self.x + ancho.max(tamano * 0.6);
                let mut max_y = self.y + tamano * (1.0 + 1.2 * (n - 1.0));
                if let Some(t) = tapa {
                    min_x = min_x.min(self.x + t.dx);
                    min_y = min_y.min(self.y + t.dy);
                    max_x = max_x.max(self.x + t.dx + t.ancho);
                    max_y = max_y.max(self.y + t.dy + t.alto);
                }
                (min_x, min_y, max_x, max_y)
            }
            Contenido::Imagen { ancho, alto, .. } => {
                (self.x, self.y, self.x + ancho, self.y + alto)
            }
        }
    }

    pub fn contiene(&self, x: f32, y: f32) -> bool {
        let (x0, y0, x1, y1) = self.caja();
        x >= x0 && x <= x1 && y >= y0 && y <= y1
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Herramienta {
    Seleccionar,
    EditarTexto,
    Texto,
    Imagen,
    Firma,
}

impl Herramienta {
    pub const TODAS: [Herramienta; 5] = [
        Herramienta::Seleccionar,
        Herramienta::EditarTexto,
        Herramienta::Texto,
        Herramienta::Imagen,
        Herramienta::Firma,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Herramienta::Seleccionar => tr!("Seleccionar", "Select"),
            Herramienta::EditarTexto => tr!("Editar texto", "Edit text"),
            Herramienta::Texto => tr!("Texto", "Text"),
            Herramienta::Imagen => tr!("Imagen", "Image"),
            Herramienta::Firma => tr!("Firma", "Signature"),
        }
    }

    pub fn descripcion(self) -> &'static str {
        match self {
            Herramienta::Seleccionar => tr!(
                "Revisa el documento, mueve elementos y cámbialos en Propiedades.",
                "Review the document, move elements and change them in Properties."
            ),
            Herramienta::EditarTexto => tr!(
                "Pulsa una línea resaltada para reescribirla. El original queda tapado, pero sigue dentro del archivo: no sirve para ocultar datos sensibles.",
                "Click a highlighted line to rewrite it. The original is covered, but it is still inside the file: this is not a way to hide sensitive data."
            ),
            Herramienta::Texto => tr!(
                "Pulsa en la página para añadir texto nuevo.",
                "Click on the page to add new text."
            ),
            Herramienta::Imagen => tr!(
                "Pulsa en la página para colocar una imagen PNG o JPG.",
                "Click on the page to place a PNG or JPG image."
            ),
            Herramienta::Firma => tr!(
                "Pulsa en la página para dibujar y colocar tu firma.",
                "Click on the page to draw and place your signature."
            ),
        }
    }
}

/// Esquina de una imagen que se arrastra para cambiar su tamano.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Esquina {
    InferiorIzquierda,
    SuperiorIzquierda,
    SuperiorDerecha,
    InferiorDerecha,
}

impl Esquina {
    pub const TODAS: [Esquina; 4] = [
        Esquina::InferiorIzquierda,
        Esquina::SuperiorIzquierda,
        Esquina::SuperiorDerecha,
        Esquina::InferiorDerecha,
    ];

    /// Punto de la esquina en coordenadas PDF: `(x, y)` es la esquina inferior
    /// izquierda de la caja y `(x + ancho, y + alto)` la superior derecha.
    pub fn punto(self, x: f32, y: f32, ancho: f32, alto: f32) -> (f32, f32) {
        match self {
            Esquina::InferiorIzquierda => (x, y),
            Esquina::SuperiorIzquierda => (x, y + alto),
            Esquina::SuperiorDerecha => (x + ancho, y + alto),
            Esquina::InferiorDerecha => (x + ancho, y),
        }
    }

    /// Esquina opuesta: queda fija mientras se arrastra la otra.
    pub fn opuesta(self) -> Esquina {
        match self {
            Esquina::InferiorIzquierda => Esquina::SuperiorDerecha,
            Esquina::SuperiorIzquierda => Esquina::InferiorDerecha,
            Esquina::SuperiorDerecha => Esquina::InferiorIzquierda,
            Esquina::InferiorDerecha => Esquina::SuperiorIzquierda,
        }
    }
}

/// Lado minimo de una imagen al redimensionarla, en puntos PDF.
pub const MIN_IMAGEN: f32 = 12.0;

/// Calcula la nueva caja `(x, y, ancho, alto)` de una imagen al arrastrar una
/// esquina hasta `(puntero_x, puntero_y)`, conservando la proporcion original.
/// La esquina opuesta queda fija.
pub fn redimensionar_proporcional(
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
    esquina: Esquina,
    puntero_x: f32,
    puntero_y: f32,
) -> (f32, f32, f32, f32) {
    if ancho <= 0.0 || alto <= 0.0 {
        return (x, y, ancho, alto);
    }
    let (ox, oy) = esquina.punto(x, y, ancho, alto);
    let (ax, ay) = esquina.opuesta().punto(x, y, ancho, alto);
    let dx = ox - ax;
    let dy = oy - ay;
    let largo2 = dx * dx + dy * dy;
    if largo2 <= 0.0 {
        return (x, y, ancho, alto);
    }
    let minimo = (MIN_IMAGEN / ancho.min(alto)).max(0.01);
    let escala = (((puntero_x - ax) * dx + (puntero_y - ay) * dy) / largo2).clamp(minimo, 100.0);
    let nuevo_ancho = ancho * escala;
    let nuevo_alto = alto * escala;
    let (nx, ny) = match esquina {
        Esquina::InferiorIzquierda => (ax - nuevo_ancho, ay - nuevo_alto),
        Esquina::SuperiorIzquierda => (ax - nuevo_ancho, ay),
        Esquina::SuperiorDerecha => (ax, ay),
        Esquina::InferiorDerecha => (ax, ay - nuevo_alto),
    };
    (nx, ny, nuevo_ancho, nuevo_alto)
}

/// Calcula la nueva caja `(x, y, ancho, alto)` de una imagen al arrastrar una
/// esquina hasta `(puntero_x, puntero_y)`, sin conservar la proporcion:
/// ancho y alto cambian de forma independiente. La esquina opuesta queda fija.
pub fn redimensionar_libre(
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
    esquina: Esquina,
    puntero_x: f32,
    puntero_y: f32,
) -> (f32, f32, f32, f32) {
    if ancho <= 0.0 || alto <= 0.0 {
        return (x, y, ancho, alto);
    }
    let (ax, ay) = esquina.opuesta().punto(x, y, ancho, alto);
    let nuevo_ancho = match esquina {
        Esquina::InferiorIzquierda | Esquina::SuperiorIzquierda => ax - puntero_x,
        Esquina::SuperiorDerecha | Esquina::InferiorDerecha => puntero_x - ax,
    }
    .clamp(MIN_IMAGEN, ancho * 100.0);
    let nuevo_alto = match esquina {
        Esquina::InferiorIzquierda | Esquina::InferiorDerecha => ay - puntero_y,
        Esquina::SuperiorIzquierda | Esquina::SuperiorDerecha => puntero_y - ay,
    }
    .clamp(MIN_IMAGEN, alto * 100.0);
    let (nx, ny) = match esquina {
        Esquina::InferiorIzquierda => (ax - nuevo_ancho, ay - nuevo_alto),
        Esquina::SuperiorIzquierda => (ax - nuevo_ancho, ay),
        Esquina::SuperiorDerecha => (ax, ay),
        Esquina::InferiorDerecha => (ax, ay - nuevo_alto),
    };
    (nx, ny, nuevo_ancho, nuevo_alto)
}

/// Editor con historial de deshacer y rehacer.
pub struct Editor {
    pub elementos: Vec<Elemento>,
    pub seleccionado: Option<u64>,
    pub herramienta: Herramienta,
    pub modificado: bool,
    siguiente_id: u64,
    pasado: Vec<Vec<Elemento>>,
    futuro: Vec<Vec<Elemento>>,
    /// Posicion en el historial del ultimo estado guardado; None si ya no se puede volver a el.
    limpio: Option<usize>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            elementos: Vec::new(),
            seleccionado: None,
            herramienta: Herramienta::Seleccionar,
            modificado: false,
            siguiente_id: 1,
            pasado: Vec::new(),
            futuro: Vec::new(),
            limpio: Some(0),
        }
    }
}

const MAX_HISTORIAL: usize = 100;

impl Editor {
    pub fn limpiar(&mut self) {
        *self = Self::default();
    }

    /// Guarda una copia del estado actual antes de un cambio.
    pub fn registrar(&mut self) {
        let posicion = self.pasado.len();
        // Si el estado guardado estaba en el futuro que se descarta, ya no se puede volver a el.
        if self.limpio.is_some_and(|marca| marca > posicion) {
            self.limpio = None;
        }
        self.pasado.push(self.elementos.clone());
        if self.pasado.len() > MAX_HISTORIAL {
            self.pasado.remove(0);
            self.limpio = match self.limpio {
                Some(0) => None,
                Some(marca) => Some(marca - 1),
                None => None,
            };
        }
        self.futuro.clear();
        self.modificado = self.limpio != Some(self.pasado.len());
    }

    /// Anota que el estado actual ya esta guardado en disco.
    pub fn marcar_guardado(&mut self) {
        self.limpio = Some(self.pasado.len());
        self.modificado = false;
    }

    pub fn agregar(&mut self, pagina: usize, x: f32, y: f32, contenido: Contenido) -> u64 {
        self.registrar();
        let id = self.siguiente_id;
        self.siguiente_id += 1;
        self.elementos.push(Elemento {
            id,
            pagina,
            x,
            y,
            contenido,
        });
        self.seleccionado = Some(id);
        id
    }

    pub fn eliminar_seleccionado(&mut self) {
        let Some(id) = self.seleccionado else { return };
        if let Some(pos) = self.elementos.iter().position(|e| e.id == id) {
            self.registrar();
            self.elementos.remove(pos);
            self.seleccionado = None;
        }
    }

    /// Aplica un cambio a un elemento y lo anota en el historial.
    pub fn cambiar<F: FnOnce(&mut Elemento)>(&mut self, id: u64, cambio: F) {
        if self.elementos.iter().any(|e| e.id == id) {
            self.registrar();
            if let Some(el) = self.elementos.iter_mut().find(|e| e.id == id) {
                cambio(el);
            }
        }
    }

    /// Mueve un elemento sin guardar historial (para arrastrarlo).
    pub fn mover_sin_registrar(&mut self, id: u64, x: f32, y: f32) {
        if let Some(el) = self.elementos.iter_mut().find(|e| e.id == id) {
            el.x = x;
            el.y = y;
        }
    }

    /// Cambia la posicion y el tamano de una imagen sin guardar historial
    /// (para redimensionarla arrastrando una esquina).
    pub fn redimensionar_sin_registrar(
        &mut self,
        id: u64,
        x: f32,
        y: f32,
        ancho: f32,
        alto: f32,
    ) {
        if let Some(el) = self.elementos.iter_mut().find(|e| e.id == id)
            && let Contenido::Imagen {
                ancho: a,
                alto: h,
                ..
            } = &mut el.contenido
        {
            el.x = x;
            el.y = y;
            *a = ancho;
            *h = alto;
        }
    }

    pub fn deshacer(&mut self) -> bool {
        let Some(previo) = self.pasado.pop() else {
            return false;
        };
        self.futuro.push(std::mem::replace(&mut self.elementos, previo));
        self.seleccionado = None;
        self.modificado = self.limpio != Some(self.pasado.len());
        true
    }

    pub fn rehacer(&mut self) -> bool {
        let Some(siguiente) = self.futuro.pop() else {
            return false;
        };
        self.pasado.push(std::mem::replace(&mut self.elementos, siguiente));
        self.seleccionado = None;
        self.modificado = self.limpio != Some(self.pasado.len());
        true
    }

    pub fn puede_deshacer(&self) -> bool {
        !self.pasado.is_empty()
    }

    pub fn puede_rehacer(&self) -> bool {
        !self.futuro.is_empty()
    }

    pub fn elemento(&self, id: u64) -> Option<&Elemento> {
        self.elementos.iter().find(|e| e.id == id)
    }

    /// Elemento mas alto (ultimo dibujado) que contiene el punto.
    pub fn tope_en(&self, pagina: usize, x: f32, y: f32) -> Option<u64> {
        self.elementos
            .iter()
            .rev()
            .find(|e| e.pagina == pagina && e.contiene(x, y))
            .map(|e| e.id)
    }
}

/// Trazo libre para dibujar la firma en pantalla.
#[derive(Default)]
pub struct Firma {
    pub trazos: Vec<Vec<Pos2>>,
}


impl Firma {
    pub fn limpiar(&mut self) {
        self.trazos.clear();
    }

    pub fn nueva_pluma(&mut self, p: Pos2) {
        self.trazos.push(vec![p]);
    }

    pub fn agregar_punto(&mut self, p: Pos2) {
        if let Some(ultimo) = self.trazos.last_mut() {
            ultimo.push(p);
        } else {
            self.trazos.push(vec![p]);
        }
    }

    pub fn tiene_tinta(&self) -> bool {
        self.trazos.iter().any(|t| t.len() >= 2)
    }

    /// Convierte los trazos en una imagen RGBA (fondo transparente) con tinta `color`.
    pub fn rasterizar(
        &self,
        ancho_logico: f32,
        alto_logico: f32,
        ancho_px: u32,
        alto_px: u32,
        grosor_px: f32,
        color: [u8; 3],
    ) -> Option<Vec<u8>> {
        if !self.tiene_tinta() || ancho_logico <= 0.0 || alto_logico <= 0.0 {
            return None;
        }
        let mut rgba = vec![0u8; (ancho_px as usize) * (alto_px as usize) * 4];
        let sx = ancho_px as f32 / ancho_logico;
        let sy = alto_px as f32 / alto_logico;
        let radio = (grosor_px * 0.5).max(1.0);

        let mut estampar = |cx: f32, cy: f32| {
            let x0 = ((cx - radio).floor() as i32).max(0);
            let x1 = ((cx + radio).ceil() as i32).min(ancho_px as i32 - 1);
            let y0 = ((cy - radio).floor() as i32).max(0);
            let y1 = ((cy + radio).ceil() as i32).min(alto_px as i32 - 1);
            for py in y0..=y1 {
                for px in x0..=x1 {
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + 0.5 - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let cobertura = (radio - dist).clamp(0.0, 1.0);
                    if cobertura <= 0.0 {
                        continue;
                    }
                    let alfa = (cobertura * 255.0).round() as u8;
                    let idx = ((py as usize) * (ancho_px as usize) + px as usize) * 4;
                    if alfa > rgba[idx + 3] {
                        rgba[idx] = color[0];
                        rgba[idx + 1] = color[1];
                        rgba[idx + 2] = color[2];
                        rgba[idx + 3] = alfa;
                    }
                }
            }
        };

        for trazo in &self.trazos {
            if trazo.len() < 2 {
                if let Some(p) = trazo.first() {
                    estampar(p.x * sx, p.y * sy);
                }
                continue;
            }
            for par in trazo.windows(2) {
                let (a, b) = (par[0], par[1]);
                let (ax, ay, bx, by) = (a.x * sx, a.y * sy, b.x * sx, b.y * sy);
                let largo = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
                let pasos = (largo / (radio * 0.4).max(0.5)).ceil().max(1.0) as usize;
                for i in 0..=pasos {
                    let t = i as f32 / pasos as f32;
                    estampar(ax + (bx - ax) * t, ay + (by - ay) * t);
                }
            }
        }
        Some(rgba)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn texto(t: &str) -> Contenido {
        Contenido::Texto {
            texto: t.to_owned(),
            tamano: 12.0,
            color: [0, 0, 0],
            fuente: Fuente::Sans,
            negrita: false,
            tapa: None,
        }
    }

    #[test]
    fn historial_deshacer_y_rehacer() {
        let mut editor = Editor::default();
        assert!(!editor.puede_deshacer());
        editor.agregar(0, 10.0, 20.0, texto("Hola"));
        assert_eq!(editor.elementos.len(), 1);
        assert!(editor.puede_deshacer());

        let id = editor.elementos[0].id;
        editor.cambiar(id, |el| {
            el.x = 50.0;
        });
        assert_eq!(editor.elemento(id).map(|e| e.x), Some(50.0));

        assert!(editor.deshacer());
        assert_eq!(editor.elemento(id).map(|e| e.x), Some(10.0));
        assert!(editor.deshacer());
        assert!(editor.elementos.is_empty());
        assert!(!editor.deshacer());

        assert!(editor.rehacer());
        assert_eq!(editor.elementos.len(), 1);
        assert!(editor.rehacer());
        assert_eq!(editor.elemento(id).map(|e| e.x), Some(50.0));
        assert!(!editor.rehacer());
    }

    #[test]
    fn un_cambio_nuevo_borra_el_futuro() {
        let mut editor = Editor::default();
        editor.agregar(0, 0.0, 0.0, texto("A"));
        editor.deshacer();
        assert!(editor.puede_rehacer());
        editor.agregar(0, 0.0, 0.0, texto("B"));
        assert!(!editor.puede_rehacer());
    }

    #[test]
    fn eliminar_y_seleccionar_arriba() {
        let mut editor = Editor::default();
        let a = editor.agregar(0, 0.0, 0.0, texto("Uno"));
        let b = editor.agregar(0, 0.0, 0.0, texto("Dos"));
        assert_eq!(editor.tope_en(0, 5.0, 5.0), Some(b));
        assert_eq!(editor.tope_en(1, 5.0, 5.0), None);
        editor.seleccionado = Some(a);
        editor.eliminar_seleccionado();
        assert_eq!(editor.elementos.len(), 1);
        assert_eq!(editor.elementos[0].id, b);
    }

    #[test]
    fn la_tapa_forma_parte_de_la_caja() {
        let mut editor = Editor::default();
        let id = editor.agregar(
            0,
            100.0,
            700.0,
            Contenido::Texto {
                texto: "Nuevo".to_owned(),
                tamano: 12.0,
                color: [0, 0, 0],
                fuente: Fuente::Sans,
                negrita: false,
                tapa: Some(Tapa {
                    dx: -10.0,
                    dy: -4.0,
                    ancho: 120.0,
                    alto: 20.0,
                    color: [255, 255, 255],
                }),
            },
        );
        let el = editor.elemento(id).expect("elemento");
        let (x0, y0, x1, y1) = el.caja();
        assert!(x0 <= 90.0);
        assert!(y0 <= 696.0);
        assert!(x1 >= 210.0);
        assert!(y1 >= 716.0);
        assert!(el.contiene(95.0, 700.0));
    }

    #[test]
    fn firma_en_blanco_no_genera_imagen() {
        let firma = Firma::default();
        assert!(firma.rasterizar(384.0, 150.0, 768, 300, 5.0, [0, 0, 0]).is_none());
    }

    #[test]
    fn redimensionar_imagen_conserva_la_proporcion() {
        let (x, y, w, h) = redimensionar_proporcional(
            100.0,
            100.0,
            160.0,
            80.0,
            Esquina::SuperiorDerecha,
            300.0,
            170.0,
        );
        assert!((x - 100.0).abs() < 0.001);
        assert!((y - 100.0).abs() < 0.001);
        assert!((w - 188.0).abs() < 0.001);
        assert!((h - 94.0).abs() < 0.001);
        assert!((w / h - 2.0).abs() < 0.001);
    }

    #[test]
    fn redimensionar_imagen_deja_fija_la_esquina_opuesta() {
        let (x, y, w, h) = redimensionar_proporcional(
            100.0,
            100.0,
            160.0,
            80.0,
            Esquina::InferiorIzquierda,
            80.0,
            40.0,
        );
        // La esquina superior derecha sigue en (260, 180).
        assert!((x + w - 260.0).abs() < 0.001);
        assert!((y + h - 180.0).abs() < 0.001);
        assert!((w / h - 2.0).abs() < 0.001);
    }

    #[test]
    fn redimensionar_imagen_respeta_el_tamano_minimo() {
        let (_, _, w, h) = redimensionar_proporcional(
            100.0,
            100.0,
            160.0,
            80.0,
            Esquina::SuperiorDerecha,
            100.0,
            100.0,
        );
        assert!(w >= MIN_IMAGEN - 0.001);
        assert!(h >= MIN_IMAGEN - 0.001);
        assert!((w / h - 2.0).abs() < 0.001);
    }

    #[test]
    fn redimensionar_libre_cambia_ancho_y_alto_por_separado() {
        let (x, y, w, h) = redimensionar_libre(
            100.0,
            100.0,
            160.0,
            80.0,
            Esquina::SuperiorDerecha,
            350.0,
            250.0,
        );
        assert!((x - 100.0).abs() < 0.001);
        assert!((y - 100.0).abs() < 0.001);
        assert!((w - 250.0).abs() < 0.001);
        assert!((h - 150.0).abs() < 0.001);
    }

    #[test]
    fn redimensionar_libre_deja_fija_la_esquina_opuesta() {
        let (x, y, w, h) = redimensionar_libre(
            100.0,
            100.0,
            160.0,
            80.0,
            Esquina::InferiorIzquierda,
            70.0,
            60.0,
        );
        // La esquina superior derecha sigue en (260, 180).
        assert!((x + w - 260.0).abs() < 0.001);
        assert!((y + h - 180.0).abs() < 0.001);
        assert!((x - 70.0).abs() < 0.001);
        assert!((y - 60.0).abs() < 0.001);
    }

    #[test]
    fn redimensionar_libre_respeta_el_tamano_minimo() {
        let (x, y, w, h) = redimensionar_libre(
            100.0,
            100.0,
            160.0,
            80.0,
            Esquina::SuperiorDerecha,
            50.0,
            50.0,
        );
        assert!((x - 100.0).abs() < 0.001);
        assert!((y - 100.0).abs() < 0.001);
        assert!((w - MIN_IMAGEN).abs() < 0.001);
        assert!((h - MIN_IMAGEN).abs() < 0.001);
    }

    #[test]
    fn deshacer_varios_cambios_actualiza_el_estado_guardado() {
        let mut editor = Editor::default();
        assert!(!editor.modificado);
        let a = editor.agregar(0, 10.0, 20.0, texto("A"));
        let b = editor.agregar(0, 30.0, 40.0, texto("B"));
        editor.cambiar(a, |el| el.x = 50.0);
        assert!(editor.modificado);

        // Sin guardar: deshacer los tres cambios vuelve al documento inicial sin cambios.
        assert!(editor.deshacer());
        assert_eq!(editor.elemento(a).map(|e| e.x), Some(10.0));
        assert!(editor.modificado);
        assert!(editor.deshacer());
        assert_eq!(editor.elementos.len(), 1);
        assert!(editor.deshacer());
        assert!(editor.elementos.is_empty());
        assert!(!editor.modificado, "al volver al estado inicial no hay cambios");

        // Rehacer hasta el estado con cambios y guardarlo.
        assert!(editor.rehacer());
        assert!(editor.rehacer());
        assert!(editor.rehacer());
        assert_eq!(editor.elemento(b).map(|e| e.y), Some(40.0));
        assert_eq!(editor.elemento(a).map(|e| e.x), Some(50.0));
        assert!(editor.modificado);
        editor.marcar_guardado();
        assert!(!editor.modificado);

        // Despues de guardar, deshacer hasta el estado inicial si es un cambio pendiente.
        assert!(editor.deshacer());
        assert!(editor.deshacer());
        assert!(editor.deshacer());
        assert!(editor.elementos.is_empty());
        assert!(editor.modificado, "el archivo guardado tiene los cambios");

        // Rehacer hasta el estado guardado deja de tener cambios pendientes.
        assert!(editor.rehacer());
        assert!(editor.rehacer());
        assert!(editor.rehacer());
        assert!(!editor.modificado);

        // Una rama nueva tras deshacer descarta el estado guardado: sigue habiendo cambios.
        assert!(editor.deshacer());
        assert!(editor.modificado);
        editor.cambiar(b, |el| el.y = 99.0);
        assert!(editor.modificado, "la rama nueva no es el estado guardado");
        assert!(editor.deshacer());
        assert!(editor.modificado);
    }

    #[test]
    fn firma_dibuja_tinta() {
        let mut firma = Firma::default();
        firma.nueva_pluma(Pos2::new(20.0, 75.0));
        firma.agregar_punto(Pos2::new(200.0, 75.0));
        let rgba = firma
            .rasterizar(384.0, 150.0, 768, 300, 5.0, [0x1F, 0x1D, 0x1A])
            .expect("debe generar imagen");
        assert_eq!(rgba.len(), 768 * 300 * 4);
        let con_alfa = rgba.chunks(4).filter(|p| p[3] > 0).count();
        assert!(con_alfa > 500, "debe haber pixeles con tinta");
    }
}
