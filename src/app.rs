use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Align2, Color32, Context, FontFamily, FontId, Frame, Layout, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, TextureId, Ui, Vec2, pos2, vec2,
};

use crate::actualizacion::{self, EstadoActualizacion};
use crate::ajustes::{self, Ajustes, TamanoInterfaz};
use crate::convertir::{self, FormatoImagen, Hoja};
use crate::edicion::{
    Contenido, Editor, Esquina, Fuente, Herramienta, Imagen, Tapa, redimensionar_libre,
    redimensionar_proporcional,
};
use crate::fuentes;
use crate::guardar;
use crate::iconos;
use crate::idioma::{self, Idioma};
use crate::novedades;
use crate::paginas::{self, PaginaOrigen};
use crate::recientes;
use crate::tema::{self, Paleta, Tema};
use crate::ventana::{self, Ventana};
use crate::visor::{self, LineaTexto, Visor};
use crate::{tr, trf};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const KOFI: &str = "https://ko-fi.com/editpdf06";
const TITULO_APP: &str = "EraPage";
/// Texto de la ventana «Acerca de».
fn descripcion() -> &'static str {
    tr!(
        "EraPage es un editor de PDF para Windows que funciona sin conexión. Abre un archivo de tu equipo y verás cada página tal como se imprime. Añade texto, imágenes o firmas, reescribe el texto que ya trae el PDF y organiza sus páginas: muévelas, gíralas, elimínalas o únelas. También convierte imágenes a PDF, exporta páginas como imágenes y comprime archivos. Todo ocurre en tu equipo: nada se envía a internet.",
        "EraPage is a PDF editor for Windows that works offline. Open a file from your computer and you will see every page exactly as it prints. Add text, images or signatures, rewrite the text already in the PDF and organize its pages: move, rotate, delete or merge them. You can also convert images to PDF, export pages as images and compress files. Everything happens on your computer: nothing is sent to the internet."
    )
}
const ANCHO_CANVAS_FIRMA: f32 = 384.0;
const ALTO_CANVAS_FIRMA: f32 = 150.0;
/// Radio en pantalla de las asas que redimensionan una imagen seleccionada.
const RADIO_ASA: f32 = 5.5;
/// Distancia en pantalla para considerar que el puntero toca un asa.
const RADIO_ASA_HIT: f32 = 11.0;

pub struct App {
    ajustes: Ajustes,
    ajustes_abierto: bool,
    /// Busqueda e instalacion de actualizaciones (boton en Ajustes).
    actualizacion: EstadoActualizacion,
    visor: Option<Visor>,
    editor: Editor,
    aviso: Option<String>,
    acerca_de: bool,
    lineas: HashMap<usize, Vec<LineaTexto>>,
    arrastre: Option<Arrastre>,
    firma_abierta: bool,
    firma: crate::edicion::Firma,
    pos_firma: Option<(f32, f32)>,
    enfocar_texto: bool,
    aspecto_bloqueado: bool,
    herramienta: Option<HerramientaAbierta>,
    siguiente_id: u64,
    /// Rutas de los PDF abiertos recientemente, el mas nuevo primero.
    recientes: Vec<PathBuf>,
    /// Texturas de los iconos SVG ya convertidos.
    iconos: iconos::Iconos,
    /// Accion pendiente de confirmar porque hay cambios sin guardar.
    pendiente: Option<AccionPendiente>,
    /// El usuario ya confirmo salir; deja cerrar la ventana.
    salir_confirmado: bool,
    /// Busqueda de texto en el PDF (Ctrl+F).
    busqueda: Busqueda,
    /// Opacidad del aviso flotante (0 oculto, 1 visible), para animarlo.
    aviso_t: f32,
    /// Ultimo texto del aviso, para que se pueda desvanecer al cerrarlo.
    aviso_texto: String,
    /// Ultimo estado conocido de la ventana (maximizada, tamano y posicion).
    ventana: Ventana,
    /// Momento del ultimo cambio de ventana, para guardarlo cuando deje de cambiar.
    ventana_cambio: Option<std::time::Instant>,
    /// Documentos abiertos en segundo plano (pestanas que no son la activa).
    fondo: Vec<Documento>,
    /// Identificadores de las pestanas abiertas, en el orden en que se muestran.
    orden: Vec<u64>,
    /// Identificador del documento cargado en los campos activos (0 si no hay).
    id_activo: u64,
    /// Siguiente identificador de pestana.
    siguiente_doc: u64,
    /// Muestra la pantalla de inicio aunque haya un documento abierto de fondo.
    en_menu: bool,
    /// Apertura pendiente de confirmar porque hay un documento editado de fondo.
    aviso_fondo: Option<AccionPendiente>,
    /// Resultado de la sincronizacion de fuentes del dispositivo en segundo plano
    /// y si se pidio desde el boton «Sincronizar».
    fuentes_recibo: Option<(std::sync::mpsc::Receiver<usize>, bool)>,
    /// Ventana de notas de parches abierta.
    novedades_abierto: bool,
}

/// Ventana de herramienta abierta (organizar, convertir, comprimir).
enum HerramientaAbierta {
    Organizar(Organizar),
    ImagenesAPdf(ImagenesAPdf),
    PdfAImagenes(PdfAImagenes),
    Comprimir(Comprimir),
}

struct PaginaVista {
    id: u64,
    documento: usize,
    pagina: usize,
    rotacion: i32,
}

struct Organizar {
    paginas: Vec<PaginaVista>,
    extras: Vec<Vec<u8>>,
    extras_nombres: Vec<String>,
}

struct ImagenesAPdf {
    rutas: Vec<PathBuf>,
    hoja: Hoja,
}

struct PdfAImagenes {
    nombre: String,
    bytes: Vec<u8>,
    formato: FormatoImagen,
    escala: f32,
}

struct Comprimir {
    nombre: String,
    bytes: Vec<u8>,
    calidad: u8,
    lado_max: u32,
}

enum AccionPagina {
    Girar(i32),
    Mover(isize),
    Quitar,
}

struct Arrastre {
    id: u64,
    origen: Pos2,
    orig_x: f32,
    orig_y: f32,
    registrado: bool,
    redimension: Option<Redimension>,
}

/// Redimensionado en curso de una imagen seleccionada.
struct Redimension {
    esquina: Esquina,
    orig_ancho: f32,
    orig_alto: f32,
}

/// Accion que se ejecuta cuando el usuario decide sobre cambios sin guardar.
#[derive(Clone)]
enum AccionPendiente {
    CerrarArchivo,
    CerrarPestana(u64),
    Abrir(PathBuf),
    Salir,
}

#[derive(Clone, Copy)]
enum DecisionCambios {
    Guardar,
    Descartar,
    Cancelar,
}

/// Decision del aviso «Hay un documento editado de fondo».
#[derive(Clone, Copy)]
enum DecisionFondo {
    Guardar,
    NoGuardar,
    Cancelar,
}

/// Documento abierto que no es el activo: sus datos quedan guardados en su pestana.
struct Documento {
    id: u64,
    visor: Visor,
    editor: Editor,
    lineas: HashMap<usize, Vec<LineaTexto>>,
    arrastre: Option<Arrastre>,
    busqueda: Busqueda,
    firma_abierta: bool,
    firma: crate::edicion::Firma,
    pos_firma: Option<(f32, f32)>,
    enfocar_texto: bool,
    aspecto_bloqueado: bool,
}

/// Estado de la barra de busqueda y de las coincidencias encontradas.
#[derive(Default)]
struct Busqueda {
    visible: bool,
    /// Pide el foco en el campo de texto en el siguiente repintado.
    enfocar: bool,
    consulta: String,
    resultados: Vec<Coincidencia>,
    indice: usize,
    /// Hay que desplazar la pagina hasta la coincidencia actual.
    ir_a: bool,
}

/// Aparicion de la consulta en una linea, en puntos PDF.
#[derive(Clone)]
struct Coincidencia {
    pagina: usize,
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
}

/// Conversion entre puntos PDF (origen abajo a la izquierda) y pantalla.
struct Mapa {
    rect: Rect,
    alto_pt: f32,
    zoom: f32,
}

impl Mapa {
    fn a_pantalla(&self, x: f32, y: f32) -> Pos2 {
        pos2(
            self.rect.left() + x * self.zoom,
            self.rect.top() + (self.alto_pt - y) * self.zoom,
        )
    }

    fn a_pdf(&self, p: Pos2) -> Pos2 {
        pos2(
            (p.x - self.rect.left()) / self.zoom,
            self.alto_pt - (p.y - self.rect.top()) / self.zoom,
        )
    }

    fn rect_pdf(&self, x: f32, y: f32, ancho: f32, alto: f32) -> Rect {
        Rect::from_min_max(
            self.a_pantalla(x, y + alto),
            self.a_pantalla(x + ancho, y),
        )
    }

    fn uv(&self) -> Rect {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ajustes = ajustes::cargar();
        idioma::fijar(ajustes.idioma);
        tema::instalar_fuentes(&cc.egui_ctx);
        tema::aplicar(&cc.egui_ctx, ajustes.tema, ajustes.animaciones);
        cc.egui_ctx.set_zoom_factor(ajustes.tamano.escala());
        let aviso = visor::pdfium().err();
        let mut app = Self {
            ajustes,
            ajustes_abierto: false,
            actualizacion: EstadoActualizacion::default(),
            visor: None,
            editor: Editor::default(),
            aviso,
            acerca_de: false,
            lineas: HashMap::new(),
            arrastre: None,
            firma_abierta: false,
            firma: crate::edicion::Firma::default(),
            pos_firma: None,
            enfocar_texto: false,
            aspecto_bloqueado: true,
            herramienta: None,
            siguiente_id: 1,
            recientes: recientes::cargar(),
            iconos: iconos::Iconos::default(),
            pendiente: None,
            salir_confirmado: false,
            busqueda: Busqueda::default(),
            aviso_t: 0.0,
            aviso_texto: String::new(),
            ventana: ventana::cargar(),
            ventana_cambio: None,
            fondo: Vec::new(),
            orden: Vec::new(),
            id_activo: 0,
            siguiente_doc: 0,
            en_menu: true,
            aviso_fondo: None,
            fuentes_recibo: None,
            novedades_abierto: false,
        };
        app.sincronizar_fuentes(&cc.egui_ctx, false);
        if let Some(ruta) = std::env::args_os().nth(1) {
            app.abrir(PathBuf::from(ruta));
        }
        app
    }

    fn paleta(&self) -> Paleta {
        Paleta::de(self.ajustes.tema)
    }

    /// Anota si la ventana esta maximizada, su tamano y su posicion.
    /// Los guarda cuando los valores dejan de cambiar o al cerrar la ventana.
    fn recordar_ventana(&mut self, ctx: &Context) {
        let (maximizada, minimizada, interior, exterior, cierre) = ctx.input(|i| {
            let v = i.viewport();
            (
                v.maximized,
                v.minimized,
                v.inner_rect,
                v.outer_rect,
                v.close_requested(),
            )
        });
        let mut actual = self.ventana;
        if let Some(m) = maximizada {
            actual.maximizada = m;
        }
        // Maximizada o minimizada, el tamano y la posicion visibles no son los normales.
        if maximizada != Some(true) && minimizada != Some(true) {
            let zoom = ctx.zoom_factor();
            if let Some(r) = interior
                && r.width() > 0.0
                && r.height() > 0.0
            {
                actual.ancho = (r.width() * zoom).round().max(ventana::ANCHO_MIN);
                actual.alto = (r.height() * zoom).round().max(ventana::ALTO_MIN);
            }
            if let Some(r) = exterior
                && r.min.x.is_finite()
                && r.min.y.is_finite()
            {
                actual.posicion = Some(((r.min.x * zoom).round(), (r.min.y * zoom).round()));
            }
        }
        if actual != self.ventana {
            self.ventana = actual;
            self.ventana_cambio = Some(std::time::Instant::now());
        }
        const PAUSA: std::time::Duration = std::time::Duration::from_millis(400);
        if let Some(desde) = self.ventana_cambio {
            let espera = PAUSA.saturating_sub(desde.elapsed());
            if cierre || espera.is_zero() {
                ventana::guardar(&self.ventana);
                self.ventana_cambio = None;
            } else {
                ctx.request_repaint_after(espera);
            }
        }
    }

    /// Recoge el resultado de la busqueda o instalacion de actualizaciones.
    fn sondear_actualizacion(&mut self, ctx: &Context) {
        use std::sync::mpsc::TryRecvError;
        let nuevo = match &self.actualizacion {
            EstadoActualizacion::Buscando(recibo) => match recibo.try_recv() {
                Ok(Ok(Some(actualizacion))) => {
                    Some(EstadoActualizacion::Disponible(Box::new(actualizacion)))
                }
                Ok(Ok(None)) => Some(EstadoActualizacion::AlDia),
                Ok(Err(mensaje)) => Some(EstadoActualizacion::Error(mensaje)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(EstadoActualizacion::Error(tr!("La búsqueda se interrumpió.", "The search was interrupted.").to_owned()))
                }
            },
            EstadoActualizacion::Instalando(recibo) => match recibo.try_recv() {
                Ok(Ok(())) => Some(EstadoActualizacion::Inactivo),
                Ok(Err(mensaje)) => Some(EstadoActualizacion::Error(mensaje)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(EstadoActualizacion::Error(
                    tr!("La instalación se interrumpió.", "The installation was interrupted.").to_owned(),
                )),
            },
            EstadoActualizacion::Inactivo
            | EstadoActualizacion::AlDia
            | EstadoActualizacion::Disponible(_)
            | EstadoActualizacion::Error(_) => None,
        };
        if let Some(estado) = nuevo {
            self.actualizacion = estado;
            ctx.request_repaint();
        }
        if matches!(
            self.actualizacion,
            EstadoActualizacion::Buscando(_) | EstadoActualizacion::Instalando(_)
        ) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Aplica tema, animaciones y tamano, y guarda los ajustes en disco.
    fn aplicar_ajustes(&mut self, ctx: &Context) {
        idioma::fijar(self.ajustes.idioma);
        tema::aplicar(ctx, self.ajustes.tema, self.ajustes.animaciones);
        ctx.set_zoom_factor(self.ajustes.tamano.escala());
        ajustes::guardar(&self.ajustes);
        ctx.request_repaint();
    }

    fn cambiar_tema(&mut self, ctx: &Context, nuevo: Tema) {
        if self.ajustes.tema != nuevo {
            self.ajustes.tema = nuevo;
            self.aplicar_ajustes(ctx);
        }
    }

    fn elegir_pdf(&mut self, ctx: &Context) {
        if let Some(ruta) = rfd::FileDialog::new()
            .add_filter(tr!("Documento PDF", "PDF document"), &["pdf"])
            .set_title(tr!("Abrir PDF", "Open PDF"))
            .pick_file()
        {
            self.abrir_con_aviso(ctx, ruta);
        }
    }

    /// Ejecuta `accion`, o pide confirmacion si hay cambios sin guardar.
    fn solicitar(&mut self, ctx: &Context, accion: AccionPendiente) {
        if self.pendiente.is_some() || self.aviso_fondo.is_some() {
            return;
        }
        let avisar = match &accion {
            AccionPendiente::Salir => self.hay_cambios(),
            AccionPendiente::CerrarArchivo => self.visor.is_some() && self.editor.modificado,
            AccionPendiente::CerrarPestana(id) => self.editado(*id),
            // Abrir otro PDF no cierra el actual: queda en su pestana.
            AccionPendiente::Abrir(_) => false,
        };
        if avisar {
            self.pendiente = Some(accion);
        } else {
            self.ejecutar(accion, ctx);
        }
    }

    fn abrir_con_aviso(&mut self, ctx: &Context, ruta: PathBuf) {
        if !es_pdf(&ruta) {
            self.aviso = Some(tr!("Solo se admiten archivos PDF.", "Only PDF files are accepted.").to_owned());
            return;
        }
        self.solicitar(ctx, AccionPendiente::Abrir(ruta));
    }

    fn ejecutar(&mut self, accion: AccionPendiente, ctx: &Context) {
        match accion {
            AccionPendiente::CerrarArchivo => {
                if self.visor.is_some() {
                    self.cerrar_pestana_ahora(self.id_activo);
                }
            }
            AccionPendiente::CerrarPestana(id) => self.cerrar_pestana_ahora(id),
            AccionPendiente::Abrir(ruta) => self.abrir(ruta),
            AccionPendiente::Salir => {
                self.salir_confirmado = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Abre un PDF en una pestana nueva. Si hay un documento editado de fondo,
    /// primero pide confirmacion.
    fn abrir(&mut self, ruta: PathBuf) {
        if !es_pdf(&ruta) {
            self.aviso = Some(tr!("Solo se admiten archivos PDF.", "Only PDF files are accepted.").to_owned());
            return;
        }
        if let Some(id) = self.ruta_abierta(&ruta) {
            self.mostrar_pestana(id);
            self.aviso = Some(tr!("Ese PDF ya está abierto en una pestaña.", "That PDF is already open in a tab.").to_owned());
            return;
        }
        if !self.editados_de_fondo().is_empty() {
            self.aviso_fondo = Some(AccionPendiente::Abrir(ruta));
            return;
        }
        self.abrir_ahora(ruta);
    }

    /// Carga el PDF en una pestana nueva, sin confirmaciones.
    fn abrir_ahora(&mut self, ruta: PathBuf) {
        match Visor::abrir(&ruta) {
            Ok(visor) => {
                self.recordar(&ruta);
                if self.visor.is_some() {
                    let anterior = self.tomar_activo();
                    self.fondo.push(anterior);
                }
                self.descargar_activo();
                self.siguiente_doc += 1;
                self.id_activo = self.siguiente_doc;
                self.orden.push(self.id_activo);
                self.visor = Some(visor);
                self.en_menu = false;
                self.aviso = None;
            }
            Err(mensaje) => {
                self.aviso = Some(mensaje);
            }
        }
    }

    /// Identificador de la pestana que ya tiene abierto un archivo, si existe.
    fn ruta_abierta(&self, ruta: &Path) -> Option<u64> {
        let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
        if self.visor.as_ref().is_some_and(|v| v.ruta == ruta) {
            return Some(self.id_activo);
        }
        self.fondo
            .iter()
            .find(|d| d.visor.ruta == ruta)
            .map(|d| d.id)
    }

    /// Muestra la pestana indicada. Si ya estaba activa, solo sale del menu.
    fn mostrar_pestana(&mut self, id: u64) {
        if id == self.id_activo && self.visor.is_some() {
            self.en_menu = false;
            self.herramienta = None;
            return;
        }
        let Some(pos) = self.fondo.iter().position(|d| d.id == id) else {
            return;
        };
        let anterior = if self.visor.is_some() {
            Some(self.tomar_activo())
        } else {
            None
        };
        let doc = self.fondo.remove(pos);
        self.poner_activo(doc);
        if let Some(anterior) = anterior {
            self.fondo.push(anterior);
        }
        self.pendiente = None;
        self.aviso_fondo = None;
    }

    /// Cierra una pestana: si era la activa, pasa a la vecina o al menu.
    fn cerrar_pestana_ahora(&mut self, id: u64) {
        let Some(pos) = self.orden.iter().position(|x| *x == id) else {
            return;
        };
        self.orden.remove(pos);
        if id == self.id_activo && self.visor.is_some() {
            self.descargar_activo();
            if !self.orden.is_empty() {
                let vecino = self.orden[pos.min(self.orden.len() - 1)];
                if let Some(p) = self.fondo.iter().position(|d| d.id == vecino) {
                    let doc = self.fondo.remove(p);
                    self.poner_activo(doc);
                }
            }
        } else if let Some(p) = self.fondo.iter().position(|d| d.id == id) {
            self.fondo.remove(p);
        }
        self.pendiente = None;
        self.aviso_fondo = None;
    }

    /// Saca el documento activo de los campos en uso y lo envuelve para guardarlo.
    fn tomar_activo(&mut self) -> Documento {
        let visor = self.visor.take().expect("debe haber un documento activo");
        Documento {
            id: self.id_activo,
            visor,
            editor: std::mem::take(&mut self.editor),
            lineas: std::mem::take(&mut self.lineas),
            arrastre: self.arrastre.take(),
            busqueda: std::mem::take(&mut self.busqueda),
            firma_abierta: std::mem::replace(&mut self.firma_abierta, false),
            firma: std::mem::take(&mut self.firma),
            pos_firma: self.pos_firma.take(),
            enfocar_texto: std::mem::replace(&mut self.enfocar_texto, false),
            aspecto_bloqueado: std::mem::replace(&mut self.aspecto_bloqueado, true),
        }
    }

    /// Carga un documento en los campos activos y lo muestra.
    fn poner_activo(&mut self, doc: Documento) {
        self.id_activo = doc.id;
        self.visor = Some(doc.visor);
        self.editor = doc.editor;
        self.lineas = doc.lineas;
        self.arrastre = doc.arrastre;
        self.busqueda = doc.busqueda;
        self.firma_abierta = doc.firma_abierta;
        self.firma = doc.firma;
        self.pos_firma = doc.pos_firma;
        self.enfocar_texto = doc.enfocar_texto;
        self.aspecto_bloqueado = doc.aspecto_bloqueado;
        self.herramienta = None;
        self.en_menu = false;
    }

    /// Deja los campos activos vacios y vuelve al menu.
    fn descargar_activo(&mut self) {
        self.visor = None;
        self.editor = Editor::default();
        self.lineas.clear();
        self.arrastre = None;
        self.busqueda = Busqueda::default();
        self.firma_abierta = false;
        self.firma = crate::edicion::Firma::default();
        self.pos_firma = None;
        self.enfocar_texto = false;
        self.aspecto_bloqueado = true;
        self.id_activo = 0;
        self.herramienta = None;
        self.en_menu = true;
    }

    /// Indica si una pestana abierta tiene cambios sin guardar.
    fn editado(&self, id: u64) -> bool {
        if id == self.id_activo && self.visor.is_some() {
            self.editor.modificado
        } else {
            self.fondo
                .iter()
                .any(|d| d.id == id && d.editor.modificado)
        }
    }

    /// Nombre visible de una pestana abierta.
    fn nombre_pestana(&self, id: u64) -> String {
        if id == self.id_activo && self.visor.is_some() {
            return self
                .visor
                .as_ref()
                .map(|v| v.nombre.clone())
                .unwrap_or_default();
        }
        self.fondo
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.visor.nombre.clone())
            .unwrap_or_else(|| tr!("el documento", "the document").to_owned())
    }

    /// Indica si algun documento abierto tiene cambios sin guardar.
    fn hay_cambios(&self) -> bool {
        (self.visor.is_some() && self.editor.modificado)
            || self.fondo.iter().any(|d| d.editor.modificado)
    }

    /// Nombres de todos los documentos abiertos con cambios sin guardar.
    fn nombres_editados(&self) -> Vec<String> {
        let mut nombres = Vec::new();
        if self.editor.modificado
            && let Some(v) = self.visor.as_ref()
        {
            nombres.push(v.nombre.clone());
        }
        for d in &self.fondo {
            if d.editor.modificado {
                nombres.push(d.visor.nombre.clone());
            }
        }
        nombres
    }

    /// Nombres de los documentos editados que no se estan viendo (o del activo si
    /// estamos en el menu). Son los que el aviso de fondo protege.
    fn editados_de_fondo(&self) -> Vec<String> {
        if self.en_menu {
            return self.nombres_editados();
        }
        self.fondo
            .iter()
            .filter(|d| d.editor.modificado)
            .map(|d| d.visor.nombre.clone())
            .collect()
    }

    /// Guarda una pestana concreta. Devuelve `true` si se guardo.
    fn guardar_pestana(&mut self, id: u64) -> bool {
        if id == self.id_activo && self.visor.is_some() {
            return self.guardar();
        }
        let resultado = {
            let Some(doc) = self.fondo.iter_mut().find(|d| d.id == id) else {
                return false;
            };
            Self::guardar_doc(doc).map(|r| (doc.visor.nombre.clone(), r))
        };
        match resultado {
            Ok((nombre, respaldo)) => {
                self.aviso = Some(trf!(
                    "PDF guardado en {nombre}. Copia de respaldo: {}.",
                    "PDF saved to {nombre}. Backup copy: {}.",
                    respaldo.display()
                ));
                true
            }
            Err(e) => {
                self.aviso = Some(e);
                false
            }
        }
    }

    /// Guarda todos los documentos abiertos con cambios. Devuelve `true` si se guardaron todos.
    fn guardar_todo_editado(&mut self) -> bool {
        if self.visor.is_some() && self.editor.modificado && !self.guardar() {
            return false;
        }
        for doc in &mut self.fondo {
            if doc.editor.modificado
                && let Err(e) = Self::guardar_doc(doc)
            {
                self.aviso = Some(e);
                return false;
            }
        }
        true
    }

    /// Sincroniza en segundo plano las fuentes instaladas en el dispositivo.
    fn sincronizar_fuentes(&mut self, ctx: &Context, manual: bool) {
        if self.fuentes_recibo.is_some() {
            return;
        }
        let (envio, recibo) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let total = fuentes::sincronizar().unwrap_or(0);
            let _ = envio.send(total);
            ctx.request_repaint();
        });
        self.fuentes_recibo = Some((recibo, manual));
    }

    /// Recoge el resultado de la sincronizacion de fuentes cuando termina.
    fn sondear_fuentes(&mut self, ctx: &Context) {
        let Some((recibo, manual)) = self.fuentes_recibo.take() else {
            return;
        };
        match recibo.try_recv() {
            Ok(total) => {
                if manual {
                    self.aviso = Some(if total > 0 {
                        trf!("Se añadieron {total} fuentes del dispositivo.", "Added {total} device fonts.")
                    } else {
                        tr!("No hay fuentes nuevas.", "There are no new fonts.").to_owned()
                    });
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.fuentes_recibo = Some((recibo, manual));
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
        }
    }

    /// Escribe el PDF con los cambios y guarda una copia de respaldo del original.
    fn escribir(visor: &mut Visor, editor: &mut Editor) -> Result<PathBuf, String> {
        let bytes = guardar::exportar(&visor.bytes, &editor.elementos)?;
        let respaldo = guardar::escribir_con_respaldo(&visor.ruta, &bytes)?;
        editor.marcar_guardado();
        visor.tamano = bytes.len() as u64;
        Ok(respaldo)
    }

    /// Guarda un documento que no es el activo.
    fn guardar_doc(doc: &mut Documento) -> Result<PathBuf, String> {
        let Documento { visor, editor, .. } = doc;
        Self::escribir(visor, editor)
    }

    /// Apunta el archivo en la lista de recientes y la guarda.
    fn recordar(&mut self, ruta: &Path) {
        let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
        recientes::anadir(&mut self.recientes, &ruta);
        recientes::guardar(&self.recientes);
    }

    /// Sobrescribe el PDF abierto con los cambios (Ctrl+S). Guarda antes una
    /// copia de respaldo del original. Devuelve `true` si se guardo.
    fn guardar(&mut self) -> bool {
        let Some(v) = self.visor.as_mut() else {
            return false;
        };
        let nombre = v.nombre.clone();
        match Self::escribir(v, &mut self.editor) {
            Ok(respaldo) => {
                self.aviso = Some(trf!(
                    "PDF guardado en {nombre}. Copia de respaldo: {}.",
                    "PDF saved to {nombre}. Backup copy: {}.",
                    respaldo.display()
                ));
                true
            }
            Err(e) => {
                self.aviso = Some(e);
                false
            }
        }
    }

    /// Guarda una copia del PDF en otra ruta. Devuelve `true` si se guardo.
    fn guardar_como(&mut self) -> bool {
        let Some(v) = self.visor.as_ref() else {
            return false;
        };
        let base = Path::new(&v.nombre)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr!("documento", "document").to_owned());
        let sugerido = trf!("{base}-editado.pdf", "{base}-edited.pdf");
        let Some(ruta) = rfd::FileDialog::new()
            .add_filter(tr!("Documento PDF", "PDF document"), &["pdf"])
            .set_file_name(&sugerido)
            .set_title(tr!("Guardar PDF", "Save PDF"))
            .save_file()
        else {
            return false;
        };
        match guardar::exportar(&v.bytes, &self.editor.elementos) {
            Ok(bytes) => match std::fs::write(&ruta, bytes) {
                Ok(()) => {
                    self.recordar(&ruta);
                    self.editor.marcar_guardado();
                    self.aviso = Some(trf!("PDF guardado en {}.", "PDF saved to {}.", ruta.display()));
                    true
                }
                Err(e) => {
                    self.aviso = Some(trf!("No se pudo guardar el archivo: {e}", "Could not save the file: {e}"));
                    false
                }
            },
            Err(e) => {
                self.aviso = Some(e);
                false
            }
        }
    }

    fn arrastrar_y_soltar(&mut self, ctx: &Context) {
        let soltados: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(ruta) = soltados.into_iter().next() {
            self.abrir_con_aviso(ctx, ruta);
        }
    }

    fn atajos(&mut self, ctx: &Context) {
        let hay_visor = self.visor.is_some() && !self.en_menu;
        let escribiendo = ctx.memory(|m| m.focused().is_some());
        let (acercar, alejar, real, ajustar, siguiente, anterior) = ctx.input_mut(|i| {
            (
                hay_visor && i.consume_key(egui::Modifiers::COMMAND, egui::Key::Plus),
                hay_visor && i.consume_key(egui::Modifiers::COMMAND, egui::Key::Minus),
                hay_visor && i.consume_key(egui::Modifiers::COMMAND, egui::Key::Num0),
                hay_visor && i.consume_key(egui::Modifiers::COMMAND, egui::Key::Num9),
                hay_visor
                    && !escribiendo
                    && (i.consume_key(egui::Modifiers::NONE, egui::Key::PageDown)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)),
                hay_visor
                    && !escribiendo
                    && (i.consume_key(egui::Modifiers::NONE, egui::Key::PageUp)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)),
            )
        });
        if let Some(v) = self.visor.as_mut() {
            if acercar {
                v.acercar();
            }
            if alejar {
                v.alejar();
            }
            if real {
                v.zoom_real();
            }
            if ajustar {
                v.ajustar_a_ventana();
            }
            if siguiente {
                v.siguiente();
            }
            if anterior {
                v.anterior();
            }
        }

        let (deshacer, rehacer, eliminar, escape) = ctx.input_mut(|i| {
            (
                hay_visor && !escribiendo && i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                hay_visor && !escribiendo && i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y),
                hay_visor && !escribiendo && i.consume_key(egui::Modifiers::NONE, egui::Key::Delete),
                hay_visor && !escribiendo && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if deshacer {
            self.editor.deshacer();
        }
        if rehacer {
            self.editor.rehacer();
        }
        if eliminar {
            self.editor.eliminar_seleccionado();
        }
        if escape {
            if let Some(arrastre) = self.arrastre.take() {
                if arrastre.registrado {
                    self.editor.deshacer();
                }
            } else {
                self.editor.seleccionado = None;
            }
        }
    }

    /// Abre la barra de busqueda y enfoca el campo de texto.
    fn abrir_busqueda(&mut self) {
        if self.visor.is_none() {
            return;
        }
        self.busqueda.visible = true;
        self.busqueda.enfocar = true;
        if !self.busqueda.consulta.trim().is_empty() {
            self.buscar();
        }
    }

    fn cerrar_busqueda(&mut self) {
        self.busqueda.visible = false;
        self.busqueda.resultados.clear();
        self.busqueda.indice = 0;
        self.busqueda.ir_a = false;
    }

    /// Busca la consulta en todas las paginas y salta a la primera coincidencia.
    fn buscar(&mut self) {
        self.busqueda.resultados.clear();
        self.busqueda.indice = 0;
        self.busqueda.ir_a = false;
        let consulta = self.busqueda.consulta.trim().to_lowercase();
        let Some(v) = self.visor.as_ref() else {
            return;
        };
        if consulta.is_empty() {
            return;
        }
        for pagina in 0..v.paginas {
            for linea in v.lineas_texto(pagina) {
                for (x, ancho) in coincidencias_en_linea(&linea, &consulta) {
                    self.busqueda.resultados.push(Coincidencia {
                        pagina,
                        x,
                        y: linea.y,
                        ancho,
                        alto: linea.alto,
                    });
                }
            }
        }
        if !self.busqueda.resultados.is_empty() {
            self.ir_a_coincidencia(0);
        }
    }

    fn ir_a_coincidencia(&mut self, indice: usize) {
        let total = self.busqueda.resultados.len();
        if total == 0 {
            return;
        }
        let indice = indice % total;
        self.busqueda.indice = indice;
        let pagina = self.busqueda.resultados[indice].pagina;
        if let Some(v) = self.visor.as_mut()
            && v.pagina != pagina
        {
            v.ir_a(pagina);
        }
        self.busqueda.ir_a = true;
    }

    fn siguiente_coincidencia(&mut self) {
        let total = self.busqueda.resultados.len();
        if total > 0 {
            self.ir_a_coincidencia((self.busqueda.indice + 1) % total);
        }
    }

    fn anterior_coincidencia(&mut self) {
        let total = self.busqueda.resultados.len();
        if total > 0 {
            self.ir_a_coincidencia((self.busqueda.indice + total - 1) % total);
        }
    }

    fn barra_busqueda(&mut self, ui: &mut Ui, pal: &Paleta) {
        let mut cerrar = false;
        let mut ir_siguiente = false;
        let mut ir_anterior = false;
        ui.horizontal_centered(|ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(tr!("Buscar", "Find")).color(pal.tinta_suave));
            let respuesta = ui.add(
                egui::TextEdit::singleline(&mut self.busqueda.consulta)
                    .hint_text(tr!("Texto a buscar", "Text to find"))
                    .desired_width(240.0),
            );
            if self.busqueda.enfocar {
                respuesta.request_focus();
                self.busqueda.enfocar = false;
            }
            if respuesta.changed() {
                self.buscar();
            }
            if respuesta.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                if ui.input(|i| i.modifiers.shift) {
                    ir_anterior = true;
                } else {
                    ir_siguiente = true;
                }
                respuesta.request_focus();
            }

            let total = self.busqueda.resultados.len();
            if !self.busqueda.consulta.trim().is_empty() {
                let texto = if total == 0 {
                    tr!("Sin coincidencias", "No matches").to_owned()
                } else {
                    trf!(
                        "{} de {}",
                        "{} of {}",
                        self.busqueda.indice + 1,
                        total
                    )
                };
                ui.label(
                    RichText::new(texto)
                        .font(FontId::new(12.5, FontFamily::Monospace))
                        .color(pal.tinta_suave),
                );
            }
            if ui
                .add_enabled(total > 0, egui::Button::new("‹").small())
                .on_hover_text(tr!(
                    "Coincidencia anterior (Mayús+Intro)",
                    "Previous match (Shift+Enter)"
                ))
                .clicked()
            {
                ir_anterior = true;
            }
            if ui
                .add_enabled(total > 0, egui::Button::new("›").small())
                .on_hover_text(tr!(
                    "Coincidencia siguiente (Intro)",
                    "Next match (Enter)"
                ))
                .clicked()
            {
                ir_siguiente = true;
            }
            if ui
                .small_button(tr!("Cerrar", "Close"))
                .on_hover_text(tr!("Cerrar búsqueda (Esc)", "Close search (Esc)"))
                .clicked()
            {
                cerrar = true;
            }
        });
        if cerrar {
            self.cerrar_busqueda();
        } else if ir_anterior {
            self.anterior_coincidencia();
        } else if ir_siguiente {
            self.siguiente_coincidencia();
        }
    }

    fn barra_superior(&mut self, ctx: &Context, ui: &mut Ui, pal: &Paleta) {
        // La barra se divide en dos zonas fijas: la izquierda para el titulo, los menus
        // y «Guardar», y la esquina derecha para el boton de tema y el de ajustes.
        // Cada boton tiene su propio rectangulo: no se solapan ni cambian de sitio.
        const ANCHO_BOTON: f32 = 32.0;
        const SEPARACION: f32 = 4.0;
        let pantalla = ui.max_rect();
        let ancho_derecha = ANCHO_BOTON * 2.0 + SEPARACION + 6.0;
        let derecha = Rect::from_min_max(
            pos2(pantalla.right() - ancho_derecha, pantalla.top()),
            pantalla.right_bottom(),
        );
        let izquierda = Rect::from_min_max(
            pantalla.left_top(),
            pos2(derecha.left() - 6.0, pantalla.bottom()),
        );

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(derecha)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = SEPARACION;
                if boton_icono(
                    &mut self.iconos,
                    ctx,
                    ui,
                    pal,
                    iconos::Icono::Engranaje,
                    tr!("Ajustes (Ctrl ,)", "Settings (Ctrl ,)"),
                ) {
                    self.ajustes_abierto = true;
                }
                // Un solo boton: muestra el modo al que se cambia y alterna con un clic.
                let (icono, alterno, ayuda) = match self.ajustes.tema {
                    Tema::Claro => (
                        iconos::Icono::Luna,
                        Tema::Oscuro,
                        tr!("Cambiar a modo oscuro", "Switch to dark mode"),
                    ),
                    Tema::Oscuro => (
                        iconos::Icono::Sol,
                        Tema::Claro,
                        tr!("Cambiar a modo claro", "Switch to light mode"),
                    ),
                };
                if boton_icono(&mut self.iconos, ctx, ui, pal, icono, ayuda) {
                    self.cambiar_tema(ctx, alterno);
                }
            },
        );

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(izquierda)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.set_clip_rect(izquierda);
                ui.label(
                    RichText::new(TITULO_APP)
                        .font(FontId::new(17.0, tema::familia_seminegrita()))
                        .color(pal.tinta),
                );
                ui.add_space(14.0);

                let visible = self.visor.is_some() && !self.en_menu;
                if visible
                    && ui
                        .button(tr!("‹ Menú", "‹ Menu"))
                        .on_hover_text(tr!(
                            "Volver al menú y dejar el documento abierto en segundo plano",
                            "Return to the menu and leave the document open in the background"
                        ))
                        .clicked()
                {
                    self.en_menu = true;
                    self.herramienta = None;
                    self.arrastre = None;
                    self.aviso_fondo = None;
                }
                ui.add_space(6.0);

                let hay_visor = visible;
                let hay_seleccion = visible && self.editor.seleccionado.is_some();
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button(tr!("Archivo", "File"), |ui| {
                        if ui
                            .add(egui::Button::new(tr!("Abrir PDF…", "Open PDF…")))
                            .clicked()
                        {
                            ui.close();
                            self.elegir_pdf(ctx);
                        }
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!("Guardar\tCtrl S", "Save\tCtrl S")),
                            )
                            .clicked()
                        {
                            ui.close();
                            self.guardar();
                        }
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!(
                                    "Guardar como…\tCtrl Mayús S",
                                    "Save as…\tCtrl Shift S"
                                )),
                            )
                            .clicked()
                        {
                            ui.close();
                            self.guardar_como();
                        }
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!("Cerrar archivo", "Close file")),
                            )
                            .clicked()
                        {
                            ui.close();
                            self.solicitar(ctx, AccionPendiente::CerrarArchivo);
                        }
                        ui.separator();
                        if ui
                            .add(egui::Button::new(tr!("Ajustes…", "Settings…")))
                            .clicked()
                        {
                            ui.close();
                            self.ajustes_abierto = true;
                        }
                        if ui.add(egui::Button::new(tr!("Salir", "Exit"))).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.menu_button(tr!("Editar", "Edit"), |ui| {
                        if ui
                            .add_enabled(
                                hay_visor && self.editor.puede_deshacer(),
                                egui::Button::new(tr!("Deshacer\tCtrl Z", "Undo\tCtrl Z")),
                            )
                            .clicked()
                        {
                            ui.close();
                            self.editor.deshacer();
                        }
                        if ui
                            .add_enabled(
                                hay_visor && self.editor.puede_rehacer(),
                                egui::Button::new(tr!("Rehacer\tCtrl Y", "Redo\tCtrl Y")),
                            )
                            .clicked()
                        {
                            ui.close();
                            self.editor.rehacer();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                hay_seleccion,
                                egui::Button::new(tr!(
                                    "Eliminar elemento\tSupr",
                                    "Delete element\tDel"
                                )),
                            )
                            .clicked()
                        {
                            ui.close();
                            self.editor.eliminar_seleccionado();
                        }
                    });
                    ui.menu_button(tr!("Ver", "View"), |ui| {
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!("Buscar…\tCtrl F", "Find…\tCtrl F")),
                            )
                            .clicked()
                        {
                            ui.close();
                            self.abrir_busqueda();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!(
                                    "Aumentar zoom\tCtrl +",
                                    "Zoom in\tCtrl +"
                                )),
                            )
                            .clicked()
                        {
                            ui.close();
                            if let Some(v) = self.visor.as_mut() {
                                v.acercar();
                            }
                        }
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!(
                                    "Reducir zoom\tCtrl −",
                                    "Zoom out\tCtrl −"
                                )),
                            )
                            .clicked()
                        {
                            ui.close();
                            if let Some(v) = self.visor.as_mut() {
                                v.alejar();
                            }
                        }
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!(
                                    "Tamaño real\tCtrl 0",
                                    "Actual size\tCtrl 0"
                                )),
                            )
                            .clicked()
                        {
                            ui.close();
                            if let Some(v) = self.visor.as_mut() {
                                v.zoom_real();
                            }
                        }
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!(
                                    "Ajustar a la ventana\tCtrl 9",
                                    "Fit to window\tCtrl 9"
                                )),
                            )
                            .clicked()
                        {
                            ui.close();
                            if let Some(v) = self.visor.as_mut() {
                                v.ajustar_a_ventana();
                            }
                        }
                        ui.separator();
                        if ui
                            .add(egui::Button::selectable(
                                self.ajustes.tema == Tema::Claro,
                                tr!("Tema claro", "Light theme"),
                            ))
                            .clicked()
                        {
                            self.cambiar_tema(ctx, Tema::Claro);
                        }
                        if ui
                            .add(egui::Button::selectable(
                                self.ajustes.tema == Tema::Oscuro,
                                tr!("Tema oscuro", "Dark theme"),
                            ))
                            .clicked()
                        {
                            self.cambiar_tema(ctx, Tema::Oscuro);
                        }
                        ui.separator();
                        if ui
                            .add(egui::Button::new(tr!("Ajustes…", "Settings…")))
                            .clicked()
                        {
                            ui.close();
                            self.ajustes_abierto = true;
                        }
                    });
                    ui.menu_button(tr!("Herramientas", "Tools"), |ui| {
                        if ui
                            .add_enabled(
                                hay_visor,
                                egui::Button::new(tr!(
                                    "Organizar páginas…",
                                    "Organize pages…"
                                )),
                            )
                            .on_hover_text(tr!(
                                "Reordenar, girar, eliminar y unir páginas",
                                "Reorder, rotate, delete and merge pages"
                            ))
                            .clicked()
                        {
                            ui.close();
                            self.abrir_organizar();
                        }
                        if ui
                            .add(egui::Button::new(tr!(
                                "Imágenes a PDF…",
                                "Images to PDF…"
                            )))
                            .clicked()
                        {
                            ui.close();
                            self.herramienta =
                                Some(HerramientaAbierta::ImagenesAPdf(ImagenesAPdf {
                                    rutas: Vec::new(),
                                    hoja: Hoja::A4,
                                }));
                        }
                        if ui
                            .add(egui::Button::new(tr!(
                                "PDF a imágenes…",
                                "PDF to images…"
                            )))
                            .clicked()
                        {
                            ui.close();
                            self.abrir_pdf_a_imagenes();
                        }
                        if ui
                            .add(egui::Button::new(tr!(
                                "Comprimir PDF…",
                                "Compress PDF…"
                            )))
                            .clicked()
                        {
                            ui.close();
                            self.abrir_comprimir();
                        }
                    });
                    ui.menu_button(tr!("Ayuda", "Help"), |ui| {
                        if ui
                            .add(egui::Button::new(tr!(
                                "Notas de parches",
                                "Release notes"
                            )))
                            .clicked()
                        {
                            ui.close();
                            self.novedades_abierto = true;
                        }
                        ui.separator();
                        if ui
                            .add(egui::Button::new(tr!(
                                "Donar con Ko-fi",
                                "Donate with Ko-fi"
                            )))
                            .clicked()
                        {
                            ui.close();
                            if open::that(KOFI).is_err() {
                                self.aviso = Some(trf!(
                                    "No se pudo abrir el navegador. El enlace es {KOFI}",
                                    "Could not open the browser. The link is {KOFI}"
                                ));
                            }
                        }
                        if ui
                            .add(egui::Button::new(trf!(
                                "Acerca de {}",
                                "About {}",
                                TITULO_APP
                            )))
                            .clicked()
                        {
                            ui.close();
                            self.acerca_de = true;
                        }
                    });
                });

                ui.add_space(6.0);
                let editado = self.editor.modificado && self.visor.is_some();
                let mut boton = egui::Button::new(RichText::new(tr!("Guardar", "Save")).color(
                    if editado {
                        pal.sobre_acento
                    } else {
                        pal.tinta
                    },
                ));
                if editado {
                    boton = boton.fill(pal.acento).stroke(Stroke::NONE);
                }
                if ui
                    .add_enabled(editado, boton)
                    .on_hover_text(tr!(
                        "Guardar los cambios del PDF en su archivo (Ctrl+S)",
                        "Save the PDF changes to its file (Ctrl+S)"
                    ))
                    .on_disabled_hover_text(tr!(
                        "No hay cambios sin guardar",
                        "There are no unsaved changes"
                    ))
                    .clicked()
                {
                    self.guardar();
                }
            },
        );
    }

    /// Pestanas de los PDF abiertos, con su boton de cerrar y el de abrir otra.
    fn barra_pestanas(&mut self, ctx: &Context, ui: &mut Ui) {
        let mut cambiar: Option<u64> = None;
        let mut cerrar: Option<u64> = None;
        let mut abrir = false;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            // La lista de pestanas tiene su propio ancho: nunca llega al boton «+».
            const ANCHO_MAS: f32 = 34.0;
            let ancho_lista = (ui.available_width() - ANCHO_MAS - 6.0).max(80.0);
            ui.allocate_ui_with_layout(
                vec2(ancho_lista, ui.available_height()),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ScrollArea::horizontal()
                        .id_salt("pestanas")
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for id in self.orden.clone() {
                                    let activa = id == self.id_activo && !self.en_menu;
                                    let editado = self.editado(id);
                                    let nombre = self.nombre_pestana(id);
                                    let texto = texto_pestana(&nombre, editado);
                                    if ui
                                        .add(egui::Button::selectable(activa, texto))
                                        .on_hover_text(format!(
                                            "{}\n{}",
                                            nombre,
                                            tr!("Ver esta pestaña", "View this tab")
                                        ))
                                        .clicked()
                                    {
                                        cambiar = Some(id);
                                    }
                                    if ui
                                        .add(egui::Button::new("×").small())
                                        .on_hover_text(tr!("Cerrar pestaña", "Close tab"))
                                        .clicked()
                                    {
                                        cerrar = Some(id);
                                    }
                                    ui.add_space(2.0);
                                }
                            });
                        });
                },
            );
            if ui
                .add(egui::Button::new("+").small())
                .on_hover_text(tr!(
                    "Abrir otro PDF en una pestaña nueva (Ctrl+O)",
                    "Open another PDF in a new tab (Ctrl+O)"
                ))
                .clicked()
            {
                abrir = true;
            }
        });
        if let Some(id) = cerrar {
            self.solicitar(ctx, AccionPendiente::CerrarPestana(id));
        } else if let Some(id) = cambiar {
            self.mostrar_pestana(id);
        } else if abrir {
            self.elegir_pdf(ctx);
        }
    }

    fn barra_estado(&mut self, ui: &mut Ui, pal: &Paleta) {
        let visible = self.visor.is_some() && !self.en_menu;
        ui.horizontal_centered(|ui| {
            ui.add_space(4.0);
            // Los controles de pagina y zoom se colocan primero, a la derecha.
            // El nombre del archivo solo usa el espacio que sobra y se recorta.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                if visible
                    && let Some(v) = self.visor.as_mut()
                {
                    if ui
                        .add_enabled(v.pagina + 1 < v.paginas, egui::Button::new("›").small())
                        .on_hover_text(tr!("Página siguiente (Av Pág)", "Next page (PgDown)"))
                        .clicked()
                    {
                        v.siguiente();
                    }
                    ui.label(
                        RichText::new(format!("{} / {}", v.pagina + 1, v.paginas))
                            .font(FontId::new(12.5, FontFamily::Monospace))
                            .color(pal.tinta),
                    );
                    if ui
                        .add_enabled(v.pagina > 0, egui::Button::new("‹").small())
                        .on_hover_text(tr!("Página anterior (Re Pág)", "Previous page (PgUp)"))
                        .clicked()
                    {
                        v.anterior();
                    }
                    ui.separator();
                    if ui
                        .add(egui::Button::new("+").small())
                        .on_hover_text(tr!("Acercar (Ctrl +)", "Zoom in (Ctrl +)"))
                        .clicked()
                    {
                        v.acercar();
                    }
                    ui.label(
                        RichText::new(format!("{} %", v.porcentaje()))
                            .font(FontId::new(12.5, FontFamily::Monospace))
                            .color(pal.tinta),
                    );
                    if ui
                        .add(egui::Button::new("−").small())
                        .on_hover_text(tr!("Alejar (Ctrl −)", "Zoom out (Ctrl −)"))
                        .clicked()
                    {
                        v.alejar();
                    }
                    if ui
                        .add_enabled(!v.ajustar, egui::Button::new(tr!("Ajustar", "Fit")).small())
                        .on_hover_text(tr!(
                            "Ajustar a la ventana (Ctrl 9)",
                            "Fit to window (Ctrl 9)"
                        ))
                        .clicked()
                    {
                        v.ajustar_a_ventana();
                    }
                    ui.separator();
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let izquierda = if let Some(v) = self.visor.as_ref().filter(|_| visible) {
                        let editado = if self.editor.modificado {
                            tr!("  ·  Editado", "  ·  Edited")
                        } else {
                            ""
                        };
                        format!("{}  ·  {}{}", v.nombre, formato_tamano(v.tamano), editado)
                    } else if self.en_menu {
                        tr!("Menú", "Menu").to_owned()
                    } else {
                        tr!("Ningún archivo abierto", "No file open").to_owned()
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(&izquierda)
                                .font(FontId::new(12.5, FontFamily::Monospace))
                                .color(pal.tinta_suave),
                        )
                        .truncate(),
                    )
                    .on_hover_text(izquierda);
                });
            });
        });
    }

    fn barra_herramientas(&mut self, ui: &mut Ui, pal: &Paleta) {
        ui.vertical_centered(|ui| {
            for h in Herramienta::TODAS {
                let activa = self.editor.herramienta == h;
                let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 44.0), Sense::click());
                let t_hover = ui.ctx().animate_bool(resp.id.with("hover"), resp.hovered());
                let t_activa = ui.ctx().animate_bool(resp.id.with("activa"), activa);
                let pintor = ui.painter();
                if t_hover > 0.001 {
                    pintor.rect_filled(
                        rect,
                        egui::CornerRadius::same(7),
                        pal.control_hover.gamma_multiply(t_hover),
                    );
                }
                if t_activa > 0.001 {
                    pintor.rect_filled(
                        rect,
                        egui::CornerRadius::same(7),
                        pal.acento.gamma_multiply(t_activa),
                    );
                }
                let color = if activa { pal.sobre_acento } else { pal.tinta };
                let icono_rect = Rect::from_center_size(rect.center(), Vec2::splat(22.0));
                iconos::herramienta(&mut self.iconos, ui.ctx(), pintor, icono_rect, h, color);
                let ayuda = format!("{}\n{}", h.nombre(), h.descripcion());
                if resp.on_hover_text(ayuda).clicked() {
                    self.editor.herramienta = h;
                }
            }
            ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                self.boton_guardar_herramientas(ui, pal);
            });
        });
    }

    /// Boton de guardar al final de la barra de herramientas: cuadrado
    /// coloreado con el icono de descarga. Solo se activa si hay cambios.
    fn boton_guardar_herramientas(&mut self, ui: &mut Ui, pal: &Paleta) {
        let editado = self.editor.modificado && self.visor.is_some();
        let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
        let pintor = ui.painter().clone();
        let t_hover = ui.ctx().animate_bool(resp.id.with("hover"), resp.hovered() && editado);
        let fondo = if editado {
            mezclar(pal.acento, Color32::WHITE, 0.14 * t_hover)
        } else {
            pal.control_hover
        };
        pintor.rect_filled(rect, egui::CornerRadius::same(7), fondo);
        let color = if editado {
            pal.sobre_acento
        } else {
            pal.tinta_suave
        };
        let icono_rect = Rect::from_center_size(rect.center(), Vec2::splat(22.0));
        self.iconos.dibujar(
            ui.ctx(),
            &pintor,
            icono_rect,
            iconos::Icono::Descargar,
            color,
        );
        let ayuda = if editado {
            tr!(
                "Guardar los cambios del PDF en su archivo (Ctrl+S)",
                "Save the PDF changes to its file (Ctrl+S)"
            )
        } else {
            tr!("No hay cambios sin guardar", "There are no unsaved changes")
        };
        let respuesta = resp.on_hover_text(ayuda);
        if editado && respuesta.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if editado && respuesta.clicked() {
            self.guardar();
        }
    }

    fn panel_miniaturas(&mut self, ctx: &Context, ui: &mut Ui, pal: &Paleta) {
        let Some(v) = self.visor.as_mut() else { return };
        let ppp = ctx.pixels_per_point();
        let ancho_tex = ((112.0 * ppp).round() as u32).clamp(112, 336);
        let alto_fila = 176.0;
        let paginas = v.paginas;
        let actual = v.pagina;
        let ancho_panel = ui.available_width().max(120.0);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, alto_fila, paginas, |ui, rango| {
                for indice in rango {
                    let (rect, respuesta) =
                        ui.allocate_exact_size(vec2(ancho_panel, alto_fila), Sense::click());
                    let seleccionada = indice == actual;
                    let caja = Rect::from_min_max(
                        pos2(rect.left() + 8.0, rect.top() + 6.0),
                        pos2(rect.right() - 8.0, rect.bottom() - 26.0),
                    );
                    let etiqueta = Rect::from_min_max(
                        pos2(rect.left(), rect.bottom() - 24.0),
                        pos2(rect.right(), rect.bottom()),
                    );
                    let pintor = ui.painter();
                    if respuesta.hovered() && !seleccionada {
                        pintor.rect_filled(rect.shrink2(vec2(4.0, 3.0)), 6.0, pal.control_hover);
                    }
                    if seleccionada {
                        pintor.rect_filled(rect.shrink2(vec2(4.0, 3.0)), 6.0, pal.control_activo);
                    }
                    if let Some((tex_id, tamano)) = v.miniatura(ctx, indice, ancho_tex) {
                        let (tw, th) = (tamano[0].max(1) as f32, tamano[1].max(1) as f32);
                        let escala = (caja.width() / tw).min(caja.height() / th);
                        let destino =
                            Rect::from_center_size(caja.center(), vec2(tw * escala, th * escala));
                        pintor.rect_filled(destino.translate(vec2(1.5, 2.5)), 2.0, pal.sombra);
                        pintor.image(
                            tex_id,
                            destino,
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        if seleccionada {
                            pintor.rect_stroke(
                                destino.expand(2.0),
                                3.0,
                                Stroke::new(2.0, pal.acento),
                                egui::StrokeKind::Outside,
                            );
                        } else {
                            let t_hover = ui.ctx().animate_bool(respuesta.id.with("hover"), respuesta.hovered());
                            if t_hover > 0.001 {
                                pintor.rect_stroke(
                                    destino.expand(2.0),
                                    3.0,
                                    Stroke::new(1.5, pal.acento.gamma_multiply(t_hover)),
                                    egui::StrokeKind::Outside,
                                );
                            }
                        }
                        pintor.rect_stroke(
                            destino,
                            0.0,
                            Stroke::new(1.0, pal.borde),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let color_numero = if seleccionada { pal.acento } else { pal.tinta_suave };
                    pintor.text(
                        etiqueta.center(),
                        Align2::CENTER_CENTER,
                        format!("{}", indice + 1),
                        FontId::new(12.5, FontFamily::Monospace),
                        color_numero,
                    );
                    if respuesta.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if respuesta.clicked() {
                        v.ir_a(indice);
                    }
                }
            });
    }

    fn calcular_vista(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
    ) -> Option<(usize, TextureId, f32, f32, f32, Vec<LineaTexto>)> {
        let v = self.visor.as_mut()?;
        let ppp = ctx.pixels_per_point();
        let disponible = ui.available_rect_before_wrap().shrink2(vec2(28.0, 22.0));
        let (ancho_pt, alto_pt) = match v.dimensiones(v.pagina) {
            Ok(t) => t,
            Err(e) => {
                self.aviso = Some(e);
                return None;
            }
        };
        let zoom = if v.ajustar {
            ((disponible.width() / ancho_pt).min(disponible.height() / alto_pt))
                .clamp(0.1, visor::ZOOM_MAX)
        } else {
            v.zoom
        };
        let zoom_anterior = v.zoom;
        v.zoom = zoom;
        if v.ajustar && (zoom - zoom_anterior).abs() > 0.001 {
            ctx.request_repaint();
        }
        let ancho_px = (ancho_pt * zoom * ppp).round() as u32;
        let textura = match v.textura(ctx, v.pagina, ancho_px) {
            Ok(t) => t,
            Err(e) => {
                self.aviso = Some(e);
                return None;
            }
        };
        let pagina = v.pagina;
        let lineas = if self.editor.herramienta == Herramienta::EditarTexto {
            self.lineas.entry(pagina).or_insert_with(|| {
                
                v.lineas_texto(pagina)
            });
            self.lineas.get(&pagina).cloned().unwrap_or_default()
        } else {
            Vec::new()
        };
        Some((pagina, textura, ancho_pt, alto_pt, zoom, lineas))
    }

    /// Resalta las coincidencias de busqueda de la pagina; la actual es mas intensa.
    fn pintar_busqueda(&self, painter: &egui::Painter, mapa: &Mapa, pal: &Paleta, pagina: usize) {
        if !self.busqueda.visible {
            return;
        }
        for (i, c) in self
            .busqueda
            .resultados
            .iter()
            .enumerate()
            .filter(|(_, c)| c.pagina == pagina)
        {
            let r = mapa.rect_pdf(c.x, c.y, c.ancho, c.alto).expand(1.0);
            let actual = i == self.busqueda.indice;
            painter.rect_filled(
                r,
                2.0,
                pal.acento.gamma_multiply(if actual { 0.42 } else { 0.18 }),
            );
            if actual {
                painter.rect_stroke(
                    r,
                    2.0,
                    Stroke::new(1.5, pal.acento),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }

    fn vista_documento(&mut self, ctx: &Context, ui: &mut Ui, pal: &Paleta) {
        let Some((pagina, textura, ancho_pt, alto_pt, zoom, lineas)) = self.calcular_vista(ctx, ui)
        else {
            return;
        };
        let tamano_pagina = vec2(ancho_pt * zoom, alto_pt * zoom);
        let margen = 28.0;

        ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let ancho_total = ui.available_width().max(tamano_pagina.x + margen * 2.0);
                let alto_total = ui.available_height().max(tamano_pagina.y + margen * 2.0);
                ui.allocate_ui_with_layout(
                    vec2(ancho_total, alto_total),
                    Layout::top_down(Align::Center),
                    |ui| {
                        ui.add_space(margen);
                        let (rect, _) = ui.allocate_exact_size(tamano_pagina, Sense::hover());
                        let mapa = Mapa {
                            rect,
                            alto_pt,
                            zoom,
                        };
                        {
                            let pintor = ui.painter();
                            pintor.rect_filled(rect.translate(vec2(2.0, 4.0)), 2.0, pal.sombra);
                            pintor.image(
                                textura,
                                rect,
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            self.pintar_busqueda(pintor, &mapa, pal, pagina);
                        }
                        self.capa_edicion(ctx, ui, &mapa, pal, pagina, &lineas);
                        if self.busqueda.ir_a
                            && let Some(c) = self.busqueda.resultados.get(self.busqueda.indice)
                            && c.pagina == pagina
                        {
                            let r = mapa.rect_pdf(c.x, c.y, c.ancho, c.alto).expand(60.0);
                            ui.scroll_to_rect(r, Some(Align::Center));
                            self.busqueda.ir_a = false;
                        }
                    },
                );
            });
    }

    /// Esquina de la imagen seleccionada que esta bajo el punto de pantalla, si hay una.
    fn asa_bajo_puntero(&self, mapa: &Mapa, pagina: usize, pantalla: Pos2) -> Option<(u64, Esquina)> {
        let id = self.editor.seleccionado?;
        let el = self.editor.elemento(id)?;
        if el.pagina != pagina || !matches!(&el.contenido, Contenido::Imagen { .. }) {
            return None;
        }
        let (x0, y0, x1, y1) = el.caja();
        for esquina in Esquina::TODAS {
            let (px, py) = esquina.punto(x0, y0, x1 - x0, y1 - y0);
            if mapa.a_pantalla(px, py).distance(pantalla) <= RADIO_ASA_HIT {
                return Some((id, esquina));
            }
        }
        None
    }

    fn capa_edicion(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        mapa: &Mapa,
        pal: &Paleta,
        pagina: usize,
        lineas: &[LineaTexto],
    ) {
        let painter = ui.painter_at(mapa.rect.expand(6.0));

        // 1. Elementos colocados en esta pagina.
        for el in self.editor.elementos.iter().filter(|e| e.pagina == pagina) {
            match &el.contenido {
                Contenido::Texto {
                    texto,
                    tamano,
                    color,
                    fuente,
                    negrita,
                    tapa,
                } => {
                    if let Some(t) = tapa {
                        let r = mapa.rect_pdf(el.x + t.dx, el.y + t.dy, t.ancho, t.alto);
                        painter.rect_filled(
                            r,
                            0.0,
                            Color32::from_rgb(t.color[0], t.color[1], t.color[2]),
                        );
                    }
                    // Misma tipografia y metricas que el PDF guardado.
                    // Las fuentes del dispositivo se cargan bajo demanda.
                    if let Fuente::Dispositivo(indice) = fuente {
                        tema::asegurar_fuente(ctx, *indice);
                    }
                    let familia = tema::familia_pdf(*fuente, *negrita);
                    let tam_px = (tamano * mapa.zoom).max(1.0);
                    let color_texto = Color32::from_rgb(color[0], color[1], color[2]);
                    for (i, linea) in crate::edicion::lineas_de_texto(texto).into_iter().enumerate() {
                        if linea.is_empty() {
                            continue;
                        }
                        let y_pdf = el.y - i as f32 * tamano * 1.15;
                        let base_pantalla = mapa.a_pantalla(el.x, y_pdf);
                        let galley = painter.layout_no_wrap(
                            linea.to_owned(),
                            FontId::new(tam_px, familia.clone()),
                            color_texto,
                        );
                        // Coloca la linea base del texto en la misma Y que usa el PDF.
                        let base = galley
                            .rows
                            .first()
                            .map(|fila| {
                                let asiento = fila
                                    .row
                                    .glyphs
                                    .first()
                                    .map(|g| g.pos.y)
                                    .unwrap_or(tam_px * 0.9);
                                fila.pos.y + asiento
                            })
                            .unwrap_or(tam_px * 0.9);
                        painter.galley(
                            pos2(base_pantalla.x, base_pantalla.y - base),
                            galley,
                            color_texto,
                        );
                    }
                }
                Contenido::Imagen { imagen, ancho, alto } => {
                    let r = mapa.rect_pdf(el.x, el.y, *ancho, *alto);
                    painter.image(imagen.textura_id(), r, mapa.uv(), Color32::WHITE);
                }
            }
            if self.editor.seleccionado == Some(el.id) {
                let (x0, y0, x1, y1) = el.caja();
                let r = mapa
                    .rect_pdf(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
                    .expand(2.0);
                painter.rect_stroke(
                    r,
                    2.0,
                    Stroke::new(1.5, pal.acento),
                    egui::StrokeKind::Outside,
                );
                // Asas circulares en las esquinas para redimensionar la imagen.
                if self.editor.herramienta == Herramienta::Seleccionar
                    && matches!(&el.contenido, Contenido::Imagen { .. })
                {
                    for esquina in Esquina::TODAS {
                        let (px, py) = esquina.punto(x0, y0, x1 - x0, y1 - y0);
                        let centro = mapa.a_pantalla(px, py);
                        painter.circle_filled(centro, RADIO_ASA, pal.acento);
                        painter.circle_stroke(
                            centro,
                            RADIO_ASA,
                            Stroke::new(1.5, Color32::WHITE),
                        );
                    }
                }
            }
        }

        // 2. Lineas de texto original resaltadas en modo "Editar texto".
        if self.editor.herramienta == Herramienta::EditarTexto {
            for l in lineas {
                let r = mapa
                    .rect_pdf(l.x - 1.0, l.y - 0.5, l.ancho + 2.0, l.alto + 1.0)
                    .expand(1.0);
                painter.rect_filled(r, 2.0, pal.acento.gamma_multiply(0.10));
                painter.rect_stroke(
                    r,
                    2.0,
                    Stroke::new(1.0, pal.acento.gamma_multiply(0.38)),
                    egui::StrokeKind::Inside,
                );
            }
        }

        // 3. Interaccion sobre la pagina.
        let resp = ui.interact(
            mapa.rect,
            ui.scope_id().with("lienzo_pagina"),
            Sense::click_and_drag(),
        );
        let puntero = resp
            .interact_pointer_pos()
            .or_else(|| ctx.input(|i| i.pointer.interact_pos()))
            .map(|p| mapa.a_pdf(p));
        let herramienta = self.editor.herramienta;

        // Cursor segun lo que hay debajo.
        if let Some(p) = puntero {
            match herramienta {
                Herramienta::Seleccionar => {
                    let sobre_asa = ctx
                        .input(|i| i.pointer.hover_pos())
                        .and_then(|pos| self.asa_bajo_puntero(mapa, pagina, pos));
                    if let Some((_, esquina)) = sobre_asa {
                        ctx.set_cursor_icon(cursor_esquina(esquina));
                    } else if self.editor.tope_en(pagina, p.x, p.y).is_some() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                }
                Herramienta::EditarTexto => {
                    if linea_en(lineas, p).is_some() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                }
                _ => {
                    if resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                    }
                }
            }
        }

        match herramienta {
            Herramienta::Seleccionar => {
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(p) = puntero {
                        let asa = ctx
                            .input(|i| i.pointer.interact_pos())
                            .and_then(|pos| self.asa_bajo_puntero(mapa, pagina, pos));
                        if let Some((id, esquina)) = asa {
                            self.editor.seleccionado = Some(id);
                            if let Some(el) = self.editor.elemento(id) {
                                let (x0, y0, x1, y1) = el.caja();
                                self.arrastre = Some(Arrastre {
                                    id,
                                    origen: p,
                                    orig_x: el.x,
                                    orig_y: el.y,
                                    registrado: false,
                                    redimension: Some(Redimension {
                                        esquina,
                                        orig_ancho: x1 - x0,
                                        orig_alto: y1 - y0,
                                    }),
                                });
                            }
                        } else if let Some(id) = self.editor.tope_en(pagina, p.x, p.y) {
                            self.editor.seleccionado = Some(id);
                            if let Some(el) = self.editor.elemento(id) {
                                self.arrastre = Some(Arrastre {
                                    id,
                                    origen: p,
                                    orig_x: el.x,
                                    orig_y: el.y,
                                    registrado: false,
                                    redimension: None,
                                });
                            }
                        } else {
                            self.arrastre = None;
                        }
                    }
                } else if resp.clicked()
                    && let Some(p) = puntero {
                        self.editor.seleccionado = self.editor.tope_en(pagina, p.x, p.y);
                    }
                if resp.dragged()
                    && let Some(p) = puntero {
                        let mut registrar = false;
                        if let Some(a) = self.arrastre.as_mut() {
                            let dx = p.x - a.origen.x;
                            let dy = p.y - a.origen.y;
                            if !a.registrado && (dx.abs() > 0.001 || dy.abs() > 0.001) {
                                a.registrado = true;
                                registrar = true;
                            }
                        }
                        if registrar {
                            self.editor.registrar();
                        }
                        if let Some(a) = &self.arrastre {
                            if let Some(r) = &a.redimension {
                                // Shift, o la casilla «Mantener proporción» desactivada,
                                // permiten estirar ancho y alto por separado.
                                let libre = ctx.input(|i| i.modifiers.shift)
                                    || !self.aspecto_bloqueado;
                                let (nx, ny, nw, nh) = if libre {
                                    redimensionar_libre(
                                        a.orig_x,
                                        a.orig_y,
                                        r.orig_ancho,
                                        r.orig_alto,
                                        r.esquina,
                                        p.x,
                                        p.y,
                                    )
                                } else {
                                    redimensionar_proporcional(
                                        a.orig_x,
                                        a.orig_y,
                                        r.orig_ancho,
                                        r.orig_alto,
                                        r.esquina,
                                        p.x,
                                        p.y,
                                    )
                                };
                                self.editor
                                    .redimensionar_sin_registrar(a.id, nx, ny, nw, nh);
                            } else {
                                let dx = p.x - a.origen.x;
                                let dy = p.y - a.origen.y;
                                self.editor.mover_sin_registrar(
                                    a.id,
                                    a.orig_x + dx,
                                    a.orig_y + dy,
                                );
                            }
                        }
                    }
                if resp.drag_stopped() || ctx.input(|i| i.pointer.any_released()) {
                    self.arrastre = None;
                }
            }
            Herramienta::EditarTexto => {
                if resp.clicked()
                    && let Some(p) = puntero
                        && let Some(l) = linea_en(lineas, p).cloned() {
                            let tamano = l.tamano.clamp(4.0, 300.0);
                            let base_y = l.y + l.alto * 0.16;
                            let tapa = Tapa {
                                dx: l.x - 0.5 - l.x,
                                dy: (l.y - 1.0) - base_y,
                                ancho: l.ancho + 1.0,
                                alto: l.alto + 2.0,
                                color: [255, 255, 255],
                            };
                            self.editor.agregar(
                                pagina,
                                l.x,
                                base_y,
                                Contenido::Texto {
                                    texto: l.texto.clone(),
                                    tamano,
                                    color: [0, 0, 0],
                                    fuente: Fuente::Sans,
                                    negrita: false,
                                    tapa: Some(tapa),
                                },
                            );
                            self.enfocar_texto = true;
                            self.editor.herramienta = Herramienta::Seleccionar;
                        }
            }
            Herramienta::Texto => {
                if resp.clicked()
                    && let Some(p) = puntero {
                        self.editor.agregar(
                            pagina,
                            p.x,
                            p.y,
                            Contenido::Texto {
                                texto: tr!("Texto nuevo", "New text").to_owned(),
                                tamano: 14.0,
                                color: [0, 0, 0],
                                fuente: Fuente::Sans,
                                negrita: false,
                                tapa: None,
                            },
                        );
                        self.enfocar_texto = true;
                        self.editor.herramienta = Herramienta::Seleccionar;
                    }
            }
            Herramienta::Imagen => {
                if resp.clicked()
                    && let Some(p) = puntero {
                        self.elegir_imagen(ctx, pagina, p);
                    }
            }
            Herramienta::Firma => {
                if resp.clicked()
                    && let Some(p) = puntero {
                        self.pos_firma = Some((p.x, p.y));
                        self.firma.limpiar();
                        self.firma_abierta = true;
                    }
            }
        }
    }

    fn elegir_imagen(&mut self, ctx: &Context, pagina: usize, p: Pos2) {
        let Some(ruta) = rfd::FileDialog::new()
            .add_filter(tr!("Imagen", "Image"), &["png", "jpg", "jpeg"])
            .set_title(tr!("Elegir imagen", "Choose image"))
            .pick_file()
        else {
            return;
        };
        let bytes = match std::fs::read(&ruta) {
            Ok(b) => b,
            Err(e) => {
                self.aviso = Some(trf!("No se pudo leer la imagen: {e}", "Could not read the image: {e}"));
                return;
            }
        };
        let imagen = match Imagen::desde_bytes(ctx, &bytes) {
            Ok(i) => i,
            Err(e) => {
                self.aviso = Some(e);
                return;
            }
        };
        let ancho = 160.0_f32;
        let alto = ancho / imagen.proporcion().max(0.01);
        self.editor.agregar(
            pagina,
            p.x - ancho / 2.0,
            p.y - alto / 2.0,
            Contenido::Imagen { imagen, ancho, alto },
        );
        self.editor.herramienta = Herramienta::Seleccionar;
    }

    fn colocar_firma(&mut self, ctx: &Context) {
        let Some(rgba) = self.firma.rasterizar(
            ANCHO_CANVAS_FIRMA,
            ALTO_CANVAS_FIRMA,
            768,
            300,
            5.0,
            [0x1F, 0x1D, 0x1A],
        ) else {
            self.firma_abierta = false;
            return;
        };
        let imagen = Imagen::desde_rgba(ctx, 768, 300, rgba, "firma");
        let ancho = 170.0_f32;
        let alto = ancho / imagen.proporcion().max(0.01);
        let pagina = self.visor.as_ref().map(|v| v.pagina).unwrap_or(0);
        let (ancho_pagina, alto_pagina) = self
            .visor
            .as_ref()
            .and_then(|v| v.dimensiones(pagina).ok())
            .unwrap_or((595.0, 842.0));
        let (x, y) = match self.pos_firma {
            Some((px, py)) => (px - ancho / 2.0, py - alto / 2.0),
            None => ((ancho_pagina - ancho) / 2.0, (alto_pagina - alto) / 2.0),
        };
        self.editor.agregar(pagina, x, y, Contenido::Imagen { imagen, ancho, alto });
        self.editor.herramienta = Herramienta::Seleccionar;
        self.firma_abierta = false;
        self.firma.limpiar();
        self.pos_firma = None;
    }

    fn panel_propiedades(&mut self, ui: &mut Ui, pal: &Paleta) {
        let Some(id) = self.editor.seleccionado else { return };
        let Some(el) = self.editor.elemento(id).cloned() else {
            self.editor.seleccionado = None;
            return;
        };
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 12.0).max(140.0));
                        self.contenido_propiedades(ui, pal, id, el);
                    });
                });
            });
    }

    fn contenido_propiedades(&mut self, ui: &mut Ui, pal: &Paleta, id: u64, el: crate::edicion::Elemento) {
        ui.label(
            RichText::new(tr!("Propiedades", "Properties"))
                .font(FontId::new(15.0, tema::familia_seminegrita()))
                .color(pal.tinta),
        );
        ui.add_space(8.0);

        match el.contenido.clone() {
            Contenido::Texto {
                texto: mut texto_actual,
                mut tamano,
                mut color,
                fuente,
                mut negrita,
                tapa,
            } => {
                ui.label(RichText::new(tr!("Texto", "Text")).color(pal.tinta_suave).small());
                let original = texto_actual.clone();
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut texto_actual)
                        .desired_width(f32::INFINITY)
                        .desired_rows(2),
                );
                if resp.changed() && texto_actual != original {
                    let nuevo = texto_actual.clone();
                    self.editor.cambiar(id, |e| {
                        if let Contenido::Texto { texto, .. } = &mut e.contenido {
                            *texto = nuevo;
                        }
                    });
                }
                if self.enfocar_texto {
                    resp.request_focus();
                    self.enfocar_texto = false;
                }
                ui.add_space(8.0);

                ui.label(RichText::new(tr!("Fuente", "Font")).color(pal.tinta_suave).small());
                let mut nueva_fuente = fuente;
                let dispositivo = fuentes::entradas();
                egui::ComboBox::from_id_salt("fuente_elemento")
                    .selected_text(fuente.nombre())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for f in Fuente::TODAS {
                            ui.selectable_value(&mut nueva_fuente, f, f.nombre());
                        }
                        if !dispositivo.is_empty() {
                            ui.separator();
                            ui.label(
                                RichText::new(tr!("Fuentes del dispositivo", "Device fonts"))
                                    .small()
                                    .color(pal.tinta_suave),
                            );
                            for (indice, nombre) in &dispositivo {
                                ui.selectable_value(
                                    &mut nueva_fuente,
                                    Fuente::Dispositivo(*indice),
                                    nombre,
                                );
                            }
                        }
                    });
                if nueva_fuente != fuente {
                    self.editor.cambiar(id, |e| {
                        if let Contenido::Texto { fuente, .. } = &mut e.contenido {
                            *fuente = nueva_fuente;
                        }
                    });
                    if let Fuente::Dispositivo(indice) = nueva_fuente {
                        tema::asegurar_fuente(ui.ctx(), indice);
                    }
                }
                let ctx_ui = ui.ctx().clone();
                ui.horizontal(|ui| {
                    if ui
                        .small_button(tr!("Añadir fuente…", "Add font…"))
                        .on_hover_text(tr!("Elegir un archivo de fuente .ttf de tu equipo", "Choose a .ttf font file from your computer"))
                        .clicked()
                        && let Some(ruta) = rfd::FileDialog::new()
                            .add_filter(tr!("Fuente TrueType", "TrueType font"), &["ttf"])
                            .set_title(tr!("Añadir fuente", "Add font"))
                            .pick_file()
                    {
                        match fuentes::agregar(&ruta) {
                            Ok(indice) => {
                                if let Ok(datos) = fuentes::datos(indice) {
                                    tema::registrar_fuente(&ctx_ui, indice, &datos);
                                }
                                self.aviso =
                                    Some(trf!("Fuente añadida: {}.", "Font added: {}.", fuentes::nombre(indice)));
                            }
                            Err(e) => self.aviso = Some(e),
                        }
                    }
                    if ui
                        .small_button(tr!("Sincronizar", "Sync"))
                        .on_hover_text(tr!("Buscar las fuentes instaladas en este equipo", "Find the fonts installed on this computer"))
                        .clicked()
                    {
                        self.sincronizar_fuentes(&ctx_ui, true);
                    }
                });
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("Tamaño", "Size")).color(pal.tinta_suave).small());
                    let resp = ui.add(
                        egui::DragValue::new(&mut tamano)
                            .range(4.0..=200.0)
                            .speed(0.5)
                            .fixed_decimals(1)
                            .suffix(" pt"),
                    );
                    if resp.changed() {
                        let nuevo = tamano;
                        self.editor.cambiar(id, |e| {
                            if let Contenido::Texto { tamano, .. } = &mut e.contenido {
                                *tamano = nuevo;
                            }
                        });
                    }
                });
                if fuente.es_dispositivo() {
                    ui.add_enabled(false, egui::Checkbox::new(&mut negrita, tr!("Negrita", "Bold")))
                        .on_disabled_hover_text(tr!("La fuente elegida ya tiene su propio estilo.", "The chosen font already has its own style."));
                } else if ui.checkbox(&mut negrita, tr!("Negrita", "Bold")).changed() {
                    let nuevo = negrita;
                    self.editor.cambiar(id, |e| {
                        if let Contenido::Texto { negrita, .. } = &mut e.contenido {
                            *negrita = nuevo;
                        }
                    });
                }
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("Color", "Color")).color(pal.tinta_suave).small());
                    if ui.color_edit_button_srgb(&mut color).changed() {
                        let nuevo = color;
                        self.editor.cambiar(id, |e| {
                            if let Contenido::Texto { color, .. } = &mut e.contenido {
                                *color = nuevo;
                            }
                        });
                    }
                });
                ui.add_space(6.0);

                let mut x = el.x;
                let mut y = el.y;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("X").color(pal.tinta_suave).small());
                    let rx = ui.add(
                        egui::DragValue::new(&mut x)
                            .speed(1.0)
                            .fixed_decimals(1)
                            .suffix(" pt"),
                    );
                    ui.label(RichText::new("Y").color(pal.tinta_suave).small());
                    let ry = ui.add(
                        egui::DragValue::new(&mut y)
                            .speed(1.0)
                            .fixed_decimals(1)
                            .suffix(" pt"),
                    );
                    if rx.changed() || ry.changed() {
                        let (nx, ny) = (x, y);
                        self.editor.cambiar(id, |e| {
                            e.x = nx;
                            e.y = ny;
                        });
                    }
                });

                if tapa.is_some() {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr!("Tapa sobre el texto original", "Cover over the original text"))
                            .color(pal.tinta_suave)
                            .small(),
                    );
                    ui.label(
                        RichText::new(tr!("El texto original sigue dentro del archivo.", "The original text is still inside the file."))
                            .small()
                            .color(pal.tinta_suave),
                    );
                    if ui.button(tr!("Quitar tapa", "Remove cover")).clicked() {
                        self.editor.cambiar(id, |e| {
                            if let Contenido::Texto { tapa, .. } = &mut e.contenido {
                                *tapa = None;
                            }
                        });
                    }
                }
            }
            Contenido::Imagen {
                imagen: _,
                mut ancho,
                mut alto,
            } => {
                ui.label(RichText::new(tr!("Imagen", "Image")).color(pal.tinta_suave).small());
                let proporcion = match &el.contenido {
                    Contenido::Imagen { imagen, .. } => imagen.proporcion(),
                    _ => 1.0,
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("Ancho", "Width")).color(pal.tinta_suave).small());
                    let ra = ui.add(
                        egui::DragValue::new(&mut ancho)
                            .range(4.0..=2000.0)
                            .speed(1.0)
                            .fixed_decimals(1)
                            .suffix(" pt"),
                    );
                    if ra.changed() {
                        if self.aspecto_bloqueado {
                            alto = ancho / proporcion.max(0.01);
                        }
                        let (na, nb) = (ancho, alto);
                        self.editor.cambiar(id, |e| {
                            if let Contenido::Imagen { ancho, alto, .. } = &mut e.contenido {
                                *ancho = na;
                                *alto = nb;
                            }
                        });
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("Alto", "Height")).color(pal.tinta_suave).small());
                    let rb = ui.add(
                        egui::DragValue::new(&mut alto)
                            .range(4.0..=2000.0)
                            .speed(1.0)
                            .fixed_decimals(1)
                            .suffix(" pt"),
                    );
                    if rb.changed() {
                        if self.aspecto_bloqueado {
                            ancho = alto * proporcion;
                        }
                        let (na, nb) = (ancho, alto);
                        self.editor.cambiar(id, |e| {
                            if let Contenido::Imagen { ancho, alto, .. } = &mut e.contenido {
                                *ancho = na;
                                *alto = nb;
                            }
                        });
                    }
                });
                ui.checkbox(&mut self.aspecto_bloqueado, tr!("Mantener proporción", "Keep proportions"));
                ui.add_space(6.0);

                let mut x = el.x;
                let mut y = el.y;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("X").color(pal.tinta_suave).small());
                    let rx = ui.add(
                        egui::DragValue::new(&mut x)
                            .speed(1.0)
                            .fixed_decimals(1)
                            .suffix(" pt"),
                    );
                    ui.label(RichText::new("Y").color(pal.tinta_suave).small());
                    let ry = ui.add(
                        egui::DragValue::new(&mut y)
                            .speed(1.0)
                            .fixed_decimals(1)
                            .suffix(" pt"),
                    );
                    if rx.changed() || ry.changed() {
                        let (nx, ny) = (x, y);
                        self.editor.cambiar(id, |e| {
                            e.x = nx;
                            e.y = ny;
                        });
                    }
                });
            }
        }

        ui.add_space(14.0);
        if ui
            .add(
                egui::Button::new(RichText::new(tr!("Eliminar", "Delete")).color(pal.acento))
                    .corner_radius(egui::CornerRadius::same(6)),
            )
            .clicked()
        {
            self.editor.eliminar_seleccionado();
        }
    }

    fn ventana_firma(&mut self, ctx: &Context, pal: &Paleta) {
        if !self.firma_abierta {
            return;
        }
        let mut abierta = true;
        let mut usar = false;
        egui::Window::new(tr!("Firma", "Signature"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut abierta)
            .show(ctx, |ui| {
                ui.set_width(ANCHO_CANVAS_FIRMA);
                ui.label(tr!(
                    "Dibuja tu firma con el ratón.",
                    "Draw your signature with the mouse."
                ));
                ui.add_space(6.0);
                let (rect, resp) = ui.allocate_exact_size(
                    vec2(ANCHO_CANVAS_FIRMA, ALTO_CANVAS_FIRMA),
                    Sense::click_and_drag(),
                );
                let pintor = ui.painter_at(rect);
                pintor.rect_filled(rect, 4.0, Color32::WHITE);
                pintor.rect_stroke(
                    rect,
                    4.0,
                    Stroke::new(1.0, pal.borde_fuerte),
                    egui::StrokeKind::Inside,
                );
                let rel = |p: Pos2| pos2(p.x - rect.min.x, p.y - rect.min.y);
                if resp.drag_started()
                    && let Some(p) = resp.interact_pointer_pos() {
                        self.firma.nueva_pluma(rel(p));
                    }
                if resp.dragged()
                    && let Some(p) = resp.interact_pointer_pos() {
                        self.firma.agregar_punto(rel(p));
                    }
                let tinta = Color32::from_rgb(0x1F, 0x1D, 0x1A);
                for trazo in &self.firma.trazos {
                    if trazo.len() >= 2 {
                        let puntos: Vec<Pos2> = trazo
                            .iter()
                            .map(|q| pos2(rect.min.x + q.x, rect.min.y + q.y))
                            .collect();
                        pintor.add(egui::Shape::line(puntos, Stroke::new(3.0, tinta)));
                    } else if let Some(q) = trazo.first() {
                        pintor.circle_filled(pos2(rect.min.x + q.x, rect.min.y + q.y), 1.5, tinta);
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(tr!("Limpiar", "Clear")).clicked() {
                        self.firma.limpiar();
                    }
                    let puede = self.firma.tiene_tinta();
                    if ui
                        .add_enabled(
                            puede,
                            egui::Button::new(
                                RichText::new(tr!("Usar firma", "Use signature"))
                                    .color(pal.sobre_acento),
                            )
                            .fill(pal.acento)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        usar = true;
                    }
                });
            });
        if usar {
            self.colocar_firma(ctx);
        }
        if !abierta {
            self.firma_abierta = false;
            self.firma.limpiar();
        }
    }

    fn pantalla_vacia(&mut self, ui: &mut Ui, pal: &Paleta) {
        let disp = ui.available_rect_before_wrap();
        let centro = disp.center();

        let marca_rect = Rect::from_center_size(pos2(centro.x, centro.y - 96.0), vec2(104.0, 102.0));
        self.iconos
            .dibujar_logo(ui.ctx(), ui.painter(), marca_rect);

        let mut y = centro.y - 24.0;
        ui.painter().text(
            pos2(centro.x, y),
            Align2::CENTER_CENTER,
            tr!("Abre un PDF para empezar", "Open a PDF to start"),
            FontId::new(26.0, tema::familia_seminegrita()),
            pal.tinta,
        );
        y += 34.0;
        ui.painter().text(
            pos2(centro.x, y),
            Align2::CENTER_CENTER,
            tr!("Arrastra un archivo aquí o elígelo desde tu equipo.", "Drag a file here or choose one from your computer."),
            FontId::new(14.5, FontFamily::Proportional),
            pal.tinta_suave,
        );
        y += 22.0;
        ui.painter().text(
            pos2(centro.x, y),
            Align2::CENTER_CENTER,
            tr!("Nada sale de tu PC.", "Nothing leaves your PC."),
            FontId::new(14.5, FontFamily::Proportional),
            pal.tinta_suave,
        );

        let boton_rect = Rect::from_center_size(pos2(centro.x, y + 48.0), vec2(168.0, 40.0));
        let respuesta = ui.interact(
            boton_rect,
            ui.scope_id().with("abrir_pdf_inicio"),
            Sense::click(),
        );
        let t_hover = ui
            .ctx()
            .animate_bool(respuesta.id.with("hover"), respuesta.hovered());
        let relleno = mezclar(pal.acento, pal.acento_hover, t_hover);
        let pintor = ui.painter();
        pintor.rect_filled(boton_rect, egui::CornerRadius::same(7), relleno);
        if t_hover > 0.001 {
            pintor.rect_stroke(
                boton_rect.expand(1.5 + t_hover * 1.5),
                egui::CornerRadius::same(8),
                Stroke::new(1.5, pal.acento.gamma_multiply(t_hover)),
                egui::StrokeKind::Outside,
            );
        }
        pintor.text(
            boton_rect.center(),
            Align2::CENTER_CENTER,
            tr!("Abrir PDF…", "Open PDF…"),
            FontId::new(15.0, tema::familia_media()),
            pal.sobre_acento,
        );
        if respuesta.clicked() {
            self.elegir_pdf(ui.ctx());
        }
        if respuesta.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // Recientes: peso y fecha se leen del disco en cada repintado.
        let recents = recientes::listar(&self.recientes);
        if recents.len() != self.recientes.len() {
            self.recientes = recents.iter().map(|r| r.ruta.clone()).collect();
            recientes::guardar(&self.recientes);
        }
        let arriba = centro.y + 124.0;
        if recents.is_empty() || disp.bottom() - arriba - 10.0 < 60.0 {
            return;
        }
        let area = Rect::from_min_max(
            pos2(disp.left() + 16.0, arriba),
            pos2(disp.right() - 16.0, disp.bottom() - 10.0),
        );
        let mut abrir_ahora: Option<PathBuf> = None;
        let mut quitar_ahora: Option<PathBuf> = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(tr!("Recientes", "Recent"))
                        .font(FontId::new(13.0, tema::familia_seminegrita()))
                        .color(pal.tinta_suave),
                );
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .id_salt("lista_recientes")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        for (i, r) in recents.iter().enumerate() {
                            let ancho = ui.available_width().min(560.0);
                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(ancho, 46.0), Sense::click());
                            let t_hover = ui
                                .ctx()
                                .animate_bool(resp.id.with("hover"), resp.hovered());
                            let pintor = ui.painter();
                            pintor.rect_filled(
                                rect,
                                egui::CornerRadius::same(7),
                                mezclar(pal.superficie, pal.control_hover, t_hover),
                            );
                            pintor.rect_stroke(
                                rect,
                                egui::CornerRadius::same(7),
                                Stroke::new(1.0, mezclar(pal.borde, pal.borde_fuerte, t_hover)),
                                egui::StrokeKind::Inside,
                            );

                            // Boton para quitar la fila de la lista.
                            let x_quitar = Rect::from_center_size(
                                pos2(rect.right() - 22.0, rect.center().y),
                                Vec2::splat(26.0),
                            );
                            let resp_quitar = ui.interact(
                                x_quitar,
                                ui.scope_id().with(("quitar_reciente", i)),
                                Sense::click(),
                            );
                            if resp_quitar.hovered() {
                                ui.painter().rect_filled(
                                    x_quitar,
                                    egui::CornerRadius::same(6),
                                    pal.control_activo,
                                );
                            }
                            let icono_quitar =
                                Rect::from_center_size(x_quitar.center(), Vec2::splat(16.0));
                            self.iconos.dibujar(
                                ui.ctx(),
                                ui.painter(),
                                icono_quitar,
                                iconos::Icono::Quitar,
                                pal.tinta_suave,
                            );
                            let resp_quitar = resp_quitar.on_hover_text(tr!("Quitar de la lista", "Remove from list"));

                            // Nombre y datos, recortados para no pisar la x.
                            let recorte = Rect::from_min_max(
                                rect.left_top(),
                                pos2(x_quitar.left() - 6.0, rect.bottom()),
                            );
                            let texto = ui.painter().with_clip_rect(recorte);
                            let x = rect.left() + 14.0;
                            texto.text(
                                pos2(x, rect.top() + 15.0),
                                Align2::LEFT_CENTER,
                                &r.nombre,
                                FontId::new(14.0, tema::familia_media()),
                                pal.tinta,
                            );
                            let fecha = r
                                .modificado
                                .map(recientes::fecha_local)
                                .unwrap_or_else(|| tr!("fecha desconocida", "unknown date").to_owned());
                            texto.text(
                                pos2(x, rect.top() + 32.0),
                                Align2::LEFT_CENTER,
                                trf!(
                                    "PDF  ·  {}  ·  Editado {}",
                                    "PDF  ·  {}  ·  Edited {}",
                                    formato_tamano(r.tamano),
                                    fecha
                                ),
                                FontId::new(12.0, FontFamily::Proportional),
                                pal.tinta_suave,
                            );

                            if resp_quitar.clicked() {
                                quitar_ahora = Some(r.ruta.clone());
                            } else if resp.clicked() {
                                abrir_ahora = Some(r.ruta.clone());
                            }
                            if resp.hovered() || resp_quitar.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                        }
                    });
            });
        });
        if let Some(ruta) = quitar_ahora {
            recientes::quitar(&mut self.recientes, &ruta);
            recientes::guardar(&self.recientes);
        } else if let Some(ruta) = abrir_ahora {
            self.abrir_con_aviso(ui.ctx(), ruta);
        }
    }

    fn capa_soltar(&self, ctx: &Context, pal: &Paleta) {
        let hay_archivo_encima = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hay_archivo_encima {
            return;
        }
        let capa = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("capa_soltar"),
        ));
        let pantalla = ctx.content_rect();
        capa.rect_filled(
            pantalla,
            0.0,
            Color32::from_rgba_unmultiplied(0xF3, 0xF0, 0xE9, 225),
        );
        let marco = pantalla.shrink(28.0);
        capa.rect_stroke(
            marco,
            egui::CornerRadius::same(12),
            Stroke::new(2.0, pal.acento),
            egui::StrokeKind::Inside,
        );
        capa.text(
            pantalla.center(),
            Align2::CENTER_CENTER,
            tr!("Suelta el PDF para abrirlo", "Drop the PDF to open it"),
            FontId::new(24.0, tema::familia_seminegrita()),
            pal.tinta,
        );
    }

    fn abrir_organizar(&mut self) {
        let Some(v) = self.visor.as_ref() else { return };
        let mut paginas = Vec::with_capacity(v.paginas);
        for pagina in 0..v.paginas {
            let id = self.siguiente_id;
            self.siguiente_id += 1;
            paginas.push(PaginaVista {
                id,
                documento: 0,
                pagina,
                rotacion: 0,
            });
        }
        self.herramienta = Some(HerramientaAbierta::Organizar(Organizar {
            paginas,
            extras: Vec::new(),
            extras_nombres: Vec::new(),
        }));
    }

    fn abrir_pdf_a_imagenes(&mut self) {
        let Some(ruta) = rfd::FileDialog::new()
            .add_filter(tr!("Documento PDF", "PDF document"), &["pdf"])
            .set_title(tr!("Elegir PDF para convertir a imágenes", "Choose PDF to convert to images"))
            .pick_file()
        else {
            return;
        };
        let resultado = std::fs::read(&ruta)
            .map_err(|e| trf!("No se pudo leer el archivo: {e}", "Could not read the file: {e}"))
            .and_then(|bytes| {
                paginas::contar_paginas(&bytes)?;
                Ok(bytes)
            });
        match resultado {
            Ok(bytes) => {
                self.herramienta = Some(HerramientaAbierta::PdfAImagenes(PdfAImagenes {
                    nombre: ruta
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| tr!("documento.pdf", "document.pdf").to_owned()),
                    bytes,
                    formato: FormatoImagen::Png,
                    escala: 2.0,
                }));
            }
            Err(e) => self.aviso = Some(e),
        }
    }

    fn abrir_comprimir(&mut self) {
        let Some(ruta) = rfd::FileDialog::new()
            .add_filter(tr!("Documento PDF", "PDF document"), &["pdf"])
            .set_title(tr!("Elegir PDF para comprimir", "Choose PDF to compress"))
            .pick_file()
        else {
            return;
        };
        let resultado = std::fs::read(&ruta)
            .map_err(|e| trf!("No se pudo leer el archivo: {e}", "Could not read the file: {e}"))
            .and_then(|bytes| {
                paginas::contar_paginas(&bytes)?;
                Ok(bytes)
            });
        match resultado {
            Ok(bytes) => {
                self.herramienta = Some(HerramientaAbierta::Comprimir(Comprimir {
                    nombre: ruta
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| tr!("documento.pdf", "document.pdf").to_owned()),
                    bytes,
                    calidad: 70,
                    lado_max: 1600,
                }));
            }
            Err(e) => self.aviso = Some(e),
        }
    }

    fn ventanas_herramientas(&mut self, ctx: &Context, pal: &Paleta) {
        let Some(mut herramienta) = self.herramienta.take() else { return };
        let mut abierta = true;
        match &mut herramienta {
            HerramientaAbierta::Organizar(estado) => {
                self.ventana_organizar(ctx, pal, estado, &mut abierta);
            }
            HerramientaAbierta::ImagenesAPdf(estado) => {
                self.ventana_imagenes_a_pdf(ctx, pal, estado, &mut abierta);
            }
            HerramientaAbierta::PdfAImagenes(estado) => {
                self.ventana_pdf_a_imagenes(ctx, pal, estado, &mut abierta);
            }
            HerramientaAbierta::Comprimir(estado) => {
                self.ventana_comprimir(ctx, pal, estado, &mut abierta);
            }
        }
        if abierta {
            self.herramienta = Some(herramienta);
        }
    }

    fn ventana_organizar(
        &mut self,
        ctx: &Context,
        pal: &Paleta,
        estado: &mut Organizar,
        abierta: &mut bool,
    ) {
        let mut cerrar = false;
        egui::Window::new(tr!("Organizar páginas", "Organize pages"))
            .open(abierta)
            .collapsible(false)
            .resizable(true)
            .default_size([740.0, 540.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .button(tr!("Añadir PDF…", "Add PDF…"))
                        .on_hover_text(tr!("Añade las páginas de otro PDF al final", "Add the pages of another PDF at the end"))
                        .clicked()
                        && let Some(ruta) = rfd::FileDialog::new()
                            .add_filter(tr!("Documento PDF", "PDF document"), &["pdf"])
                            .set_title(tr!("Añadir PDF", "Add PDF"))
                            .pick_file()
                    {
                        let leido = std::fs::read(&ruta)
                            .map_err(|e| trf!("No se pudo leer el archivo: {e}", "Could not read the file: {e}"))
                            .and_then(|bytes| {
                                let n = paginas::contar_paginas(&bytes)?;
                                Ok((bytes, n))
                            });
                        match leido {
                            Ok((bytes, n)) => {
                                let documento = estado.extras.len() + 1;
                                estado.extras.push(bytes);
                                estado.extras_nombres.push(
                                    ruta.file_name()
                                        .map(|s| s.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| tr!("PDF añadido", "Added PDF").to_owned()),
                                );
                                for pagina in 0..n {
                                    let id = self.siguiente_id;
                                    self.siguiente_id += 1;
                                    estado.paginas.push(PaginaVista {
                                        id,
                                        documento,
                                        pagina,
                                        rotacion: 0,
                                    });
                                }
                            }
                            Err(e) => self.aviso = Some(e),
                        }
                    }
                    if ui
                        .button(tr!("Restablecer", "Reset"))
                        .on_hover_text(tr!("Vuelve al PDF abierto, sin cambios", "Return to the open PDF, without changes"))
                        .clicked()
                    {
                        estado.extras.clear();
                        estado.extras_nombres.clear();
                        estado.paginas.clear();
                        let total = self.visor.as_ref().map(|v| v.paginas).unwrap_or(0);
                        for pagina in 0..total {
                            let id = self.siguiente_id;
                            self.siguiente_id += 1;
                            estado.paginas.push(PaginaVista {
                                id,
                                documento: 0,
                                pagina,
                                rotacion: 0,
                            });
                        }
                    }
                    ui.label(
                        RichText::new(trf!("{} páginas", "{} pages", estado.paginas.len()))
                            .color(pal.tinta_suave),
                    );
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr!("Gira, mueve o quita páginas con los botones. Al guardar se crea un PDF nuevo.", "Rotate, move or remove pages with the buttons. Saving creates a new PDF."))
                        .small()
                        .color(pal.tinta_suave),
                );
                ui.add_space(6.0);
                let mut cambio: Option<(usize, AccionPagina)> = None;
                ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let total = estado.paginas.len();
                        for indice in 0..total {
                            let PaginaVista {
                                id,
                                documento,
                                pagina,
                                rotacion,
                            } = estado.paginas[indice];
                            ui.push_id(id, |ui| {
                                Frame::new()
                                    .fill(pal.control)
                                    .stroke(Stroke::new(1.0, pal.borde))
                                    .corner_radius(egui::CornerRadius::same(6))
                                    .inner_margin(egui::Margin::same(6))
                                    .show(ui, |ui| {
                                        ui.set_width(100.0);
                                        ui.vertical_centered(|ui| {
                                            let (rect, _) = ui
                                                .allocate_exact_size(vec2(88.0, 118.0), Sense::hover());
                                            let pintor = ui.painter_at(rect);
                                            pintor.rect_filled(
                                                rect,
                                                egui::CornerRadius::same(4),
                                                pal.superficie,
                                            );
                                            if documento == 0 {
                                                let ancho_px = ((88.0 * ctx.pixels_per_point()) as u32)
                                                    .clamp(80, 320);
                                                if let Some(v) = self.visor.as_mut()
                                                    && let Some((tex, tam)) =
                                                        v.miniatura(ctx, pagina, ancho_px)
                                                {
                                                    let r = rect_ajustado(rect.shrink(3.0), tam);
                                                    pintor.image(
                                                        tex,
                                                        r,
                                                        Rect::from_min_max(
                                                            pos2(0.0, 0.0),
                                                            pos2(1.0, 1.0),
                                                        ),
                                                        Color32::WHITE,
                                                    );
                                                }
                                            } else {
                                                let nombre = estado
                                                    .extras_nombres
                                                    .get(documento - 1)
                                                    .map(|s| s.as_str())
                                                    .unwrap_or(tr!("PDF añadido", "Added PDF"));
                                                pintor.text(
                                                    rect.center(),
                                                    Align2::CENTER_CENTER,
                                                    trf!("{nombre}\nPDF añadido", "{nombre}\nAdded PDF"),
                                                    FontId::new(10.5, FontFamily::Proportional),
                                                    pal.tinta_suave,
                                                );
                                            }
                                            let mut etiqueta = trf!("Pág. {}", "Page {}", indice + 1);
                                            if rotacion != 0 {
                                                etiqueta.push_str(&format!("  ·  {rotacion}°"));
                                            }
                                            ui.label(
                                                RichText::new(etiqueta)
                                                    .font(FontId::new(12.0, FontFamily::Monospace))
                                                    .color(pal.tinta),
                                            );
                                            ui.horizontal(|ui| {
                                                if ui.small_button("⟲").on_hover_text(tr!("Girar a la izquierda", "Rotate left")).clicked() {
                                                    cambio = Some((indice, AccionPagina::Girar(-90)));
                                                }
                                                if ui.small_button("⟳").on_hover_text(tr!("Girar a la derecha", "Rotate right")).clicked() {
                                                    cambio = Some((indice, AccionPagina::Girar(90)));
                                                }
                                                if ui
                                                    .add_enabled(indice > 0, egui::Button::new("←").small())
                                                    .on_hover_text(tr!("Mover antes", "Move earlier"))
                                                    .clicked()
                                                {
                                                    cambio = Some((indice, AccionPagina::Mover(-1)));
                                                }
                                                if ui
                                                    .add_enabled(indice + 1 < total, egui::Button::new("→").small())
                                                    .on_hover_text(tr!("Mover después", "Move later"))
                                                    .clicked()
                                                {
                                                    cambio = Some((indice, AccionPagina::Mover(1)));
                                                }
                                                if ui
                                                    .add_enabled(total > 1, egui::Button::new("✕").small())
                                                    .on_hover_text(tr!("Quitar página", "Remove page"))
                                                    .clicked()
                                                {
                                                    cambio = Some((indice, AccionPagina::Quitar));
                                                }
                                            });
                                        });
                                    });
                            });
                        }
                    });
                });
                if let Some((indice, accion)) = cambio {
                    match accion {
                        AccionPagina::Girar(grados) => {
                            if let Some(p) = estado.paginas.get_mut(indice) {
                                p.rotacion = (p.rotacion + grados).rem_euclid(360);
                            }
                        }
                        AccionPagina::Mover(paso) => {
                            let destino = indice as isize + paso;
                            if destino >= 0 && (destino as usize) < estado.paginas.len() {
                                estado.paginas.swap(indice, destino as usize);
                            }
                        }
                        AccionPagina::Quitar => {
                            if estado.paginas.len() > 1 {
                                estado.paginas.remove(indice);
                            }
                        }
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let base = self
                        .visor
                        .as_ref()
                        .map(|v| nombre_base(&v.nombre))
                        .unwrap_or_else(|| tr!("documento", "document").to_owned());
                    if ui
                        .add_enabled(!estado.paginas.is_empty(), egui::Button::new(tr!("Guardar como PDF…", "Save as PDF…")))
                        .clicked()
                        && let Some(ruta) = rfd::FileDialog::new()
                            .add_filter(tr!("Documento PDF", "PDF document"), &["pdf"])
                            .set_file_name(trf!("{base}-organizado.pdf", "{base}-organized.pdf"))
                            .set_title(tr!("Guardar PDF organizado", "Save organized PDF"))
                            .save_file()
                    {
                        let resultado = (|| -> Result<(), String> {
                            let Some(v) = self.visor.as_ref() else {
                                return Err(tr!("No hay ningún PDF abierto.", "No PDF is open.").to_owned());
                            };
                            let mut docs = vec![v.bytes.clone()];
                            docs.extend(estado.extras.iter().cloned());
                            let pedidas: Vec<PaginaOrigen> = estado
                                .paginas
                                .iter()
                                .map(|p| PaginaOrigen {
                                    documento: p.documento,
                                    pagina: p.pagina,
                                    rotacion: p.rotacion,
                                })
                                .collect();
                            let bytes = paginas::componer(&docs, &pedidas)?;
                            std::fs::write(&ruta, bytes)
                                .map_err(|e| trf!("No se pudo guardar el archivo: {e}", "Could not save the file: {e}"))
                        })();
                        match resultado {
                            Ok(()) => {
                                self.aviso = Some(trf!("PDF guardado en {}.", "PDF saved to {}.", ruta.display()));
                                cerrar = true;
                            }
                            Err(e) => self.aviso = Some(e),
                        }
                    }
                    if ui.button(tr!("Cerrar", "Close")).clicked() {
                        cerrar = true;
                    }
                });
            });
        if cerrar {
            *abierta = false;
        }
    }

    fn ventana_imagenes_a_pdf(
        &mut self,
        ctx: &Context,
        pal: &Paleta,
        estado: &mut ImagenesAPdf,
        abierta: &mut bool,
    ) {
        let mut cerrar = false;
        egui::Window::new(tr!("Imágenes a PDF", "Images to PDF"))
            .open(abierta)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                ui.set_width(430.0);
                ui.label(
                    RichText::new(tr!("Crea un PDF con una página por imagen (PNG o JPG).", "Create a PDF with one page per image (PNG or JPG)."))
                        .small()
                        .color(pal.tinta_suave),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(tr!("Elegir imágenes…", "Choose images…")).clicked()
                        && let Some(rutas) = rfd::FileDialog::new()
                            .add_filter(tr!("Imágenes", "Images"), &["png", "jpg", "jpeg"])
                            .add_filter(tr!("Todos los archivos", "All files"), &["*"])
                            .set_title(tr!("Elegir imágenes", "Choose images"))
                            .pick_files()
                    {
                        estado.rutas = rutas;
                    }
                    if ui
                        .add_enabled(!estado.rutas.is_empty(), egui::Button::new(tr!("Vaciar lista", "Clear list")))
                        .clicked()
                    {
                        estado.rutas.clear();
                    }
                });
                ui.add_space(6.0);
                if estado.rutas.is_empty() {
                    ui.label(RichText::new(tr!("Ninguna imagen elegida.", "No image chosen.")).color(pal.tinta_suave));
                } else {
                    ScrollArea::vertical().max_height(170.0).show(ui, |ui| {
                        for ruta in &estado.rutas {
                            let tamano = std::fs::metadata(ruta).map(|m| m.len()).unwrap_or(0);
                            ui.label(format!(
                                "{}  ·  {}",
                                ruta.file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default(),
                                formato_tamano(tamano)
                            ));
                        }
                    });
                }
                ui.add_space(8.0);
                egui::ComboBox::from_id_salt("hoja_imagenes_a_pdf")
                    .selected_text(match estado.hoja {
                        Hoja::A4 => tr!("Hoja A4", "A4 page"),
                        Hoja::Imagen => tr!("Tamaño de la imagen", "Image size"),
                    })
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut estado.hoja, Hoja::A4, tr!("Hoja A4", "A4 page"));
                        ui.selectable_value(&mut estado.hoja, Hoja::Imagen, tr!("Tamaño de la imagen", "Image size"));
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!estado.rutas.is_empty(), egui::Button::new(tr!("Crear PDF…", "Create PDF…")))
                        .clicked()
                        && let Some(ruta) = rfd::FileDialog::new()
                            .add_filter(tr!("Documento PDF", "PDF document"), &["pdf"])
                            .set_file_name(tr!("imagenes.pdf", "images.pdf"))
                            .set_title(tr!("Guardar PDF", "Save PDF"))
                            .save_file()
                    {
                        let resultado = (|| -> Result<(), String> {
                            let mut imagenes = Vec::with_capacity(estado.rutas.len());
                            for r in &estado.rutas {
                                imagenes.push(std::fs::read(r).map_err(|e| {
                                    trf!("No se pudo leer {}: {e}", "Could not read {}: {e}", r.display())
                                })?);
                            }
                            let bytes = convertir::imagenes_a_pdf(&imagenes, estado.hoja)?;
                            std::fs::write(&ruta, bytes)
                                .map_err(|e| trf!("No se pudo guardar el archivo: {e}", "Could not save the file: {e}"))
                        })();
                        match resultado {
                            Ok(()) => {
                                self.aviso =
                                    Some(trf!("PDF creado en {}.", "PDF created at {}.", ruta.display()));
                                cerrar = true;
                            }
                            Err(e) => self.aviso = Some(e),
                        }
                    }
                    if ui.button(tr!("Cerrar", "Close")).clicked() {
                        cerrar = true;
                    }
                });
            });
        if cerrar {
            *abierta = false;
        }
    }

    fn ventana_pdf_a_imagenes(
        &mut self,
        ctx: &Context,
        pal: &Paleta,
        estado: &mut PdfAImagenes,
        abierta: &mut bool,
    ) {
        let mut cerrar = false;
        egui::Window::new(tr!("PDF a imágenes", "PDF to images"))
            .open(abierta)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                ui.set_width(430.0);
                ui.label(format!("{}  ·  {}", estado.nombre, formato_tamano(estado.bytes.len() as u64)));
                ui.add_space(8.0);
                ui.label(
                    RichText::new(tr!("Cada página se guarda como una imagen en la carpeta que elijas.", "Each page is saved as an image in the folder you choose."))
                        .small()
                        .color(pal.tinta_suave),
                );
                ui.add_space(8.0);
                egui::ComboBox::from_id_salt("formato_pdf_a_imagenes")
                    .selected_text(match estado.formato {
                        FormatoImagen::Png => tr!("PNG (sin pérdida)", "PNG (lossless)"),
                        FormatoImagen::Jpg => tr!("JPG (archivo más pequeño)", "JPG (smaller file)"),
                    })
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut estado.formato,
                            FormatoImagen::Png,
                            tr!("PNG (sin pérdida)", "PNG (lossless)"),
                        );
                        ui.selectable_value(
                            &mut estado.formato,
                            FormatoImagen::Jpg,
                            tr!("JPG (archivo más pequeño)", "JPG (smaller file)"),
                        );
                    });
                ui.add_space(4.0);
                egui::ComboBox::from_id_salt("resolucion_pdf_a_imagenes")
                    .selected_text(match estado.escala.round() as i32 {
                        1 => tr!("72 ppp (1×)", "72 dpi (1×)"),
                        3 => tr!("216 ppp (3×)", "216 dpi (3×)"),
                        _ => tr!("144 ppp (2×)", "144 dpi (2×)"),
                    })
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut estado.escala, 1.0, tr!("72 ppp (1×)", "72 dpi (1×)"));
                        ui.selectable_value(&mut estado.escala, 2.0, tr!("144 ppp (2×)", "144 dpi (2×)"));
                        ui.selectable_value(&mut estado.escala, 3.0, tr!("216 ppp (3×)", "216 dpi (3×)"));
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(tr!("Convertir…", "Convert…")).clicked()
                        && let Some(carpeta) = rfd::FileDialog::new()
                            .set_title(tr!("Carpeta donde guardar las imágenes", "Folder to save the images"))
                            .pick_folder()
                    {
                        let base = nombre_base(&estado.nombre);
                        match convertir::pdf_a_imagenes(
                            &estado.bytes,
                            estado.formato,
                            estado.escala,
                            &carpeta,
                            &base,
                        ) {
                            Ok(rutas) => {
                                self.aviso = Some(trf!(
                                    "Se guardaron {} imágenes en {}.",
                                    "Saved {} images to {}.",
                                    rutas.len(),
                                    carpeta.display()
                                ));
                                cerrar = true;
                            }
                            Err(e) => self.aviso = Some(e),
                        }
                    }
                    if ui.button(tr!("Cerrar", "Close")).clicked() {
                        cerrar = true;
                    }
                });
            });
        if cerrar {
            *abierta = false;
        }
    }

    fn ventana_comprimir(
        &mut self,
        ctx: &Context,
        pal: &Paleta,
        estado: &mut Comprimir,
        abierta: &mut bool,
    ) {
        let mut cerrar = false;
        egui::Window::new(tr!("Comprimir PDF", "Compress PDF"))
            .open(abierta)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                ui.set_width(430.0);
                ui.label(format!("{}  ·  {}", estado.nombre, formato_tamano(estado.bytes.len() as u64)));
                ui.add_space(8.0);
                ui.label(
                    RichText::new(tr!("Las imágenes del PDF se convierten a JPEG y se reducen si son muy grandes. El texto no cambia.", "Images in the PDF are converted to JPEG and reduced if they are too large. The text does not change."))
                        .small()
                        .color(pal.tinta_suave),
                );
                ui.add_space(8.0);
                ui.spacing_mut().slider_width = 220.0;
                ui.add(egui::Slider::new(&mut estado.calidad, 30..=95).text(tr!("Calidad JPEG", "JPEG quality")));
                ui.add_space(4.0);
                egui::ComboBox::from_id_salt("lado_max_comprimir")
                    .selected_text(trf!("Lado máximo: {} px", "Maximum side: {} px", estado.lado_max))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for lado in [1200u32, 1600, 2400, 4000] {
                            ui.selectable_value(&mut estado.lado_max, lado, trf!("Lado máximo: {lado} px", "Maximum side: {lado} px"));
                        }
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(tr!("Comprimir y guardar…", "Compress and save…")).clicked()
                        && let Some(ruta) = rfd::FileDialog::new()
                            .add_filter(tr!("Documento PDF", "PDF document"), &["pdf"])
                            .set_file_name(trf!(
                                "{}-comprimido.pdf",
                                "{}-compressed.pdf",
                                nombre_base(&estado.nombre)
                            ))
                            .set_title(tr!("Guardar PDF comprimido", "Save compressed PDF"))
                            .save_file()
                    {
                        let resultado = (|| -> Result<(usize, usize), String> {
                            let nuevo = convertir::comprimir_pdf(
                                &estado.bytes,
                                estado.calidad,
                                estado.lado_max,
                            )?;
                            let antes = estado.bytes.len();
                            let tamano_nuevo = nuevo.len();
                            // Si no se reduce nada, se guarda el original sin cambios.
                            let (bytes, despues) = if tamano_nuevo < antes {
                                (nuevo, tamano_nuevo)
                            } else {
                                (estado.bytes.clone(), antes)
                            };
                            std::fs::write(&ruta, bytes)
                                .map_err(|e| trf!("No se pudo guardar el archivo: {e}", "Could not save the file: {e}"))?;
                            Ok((antes, despues))
                        })();
                        match resultado {
                            Ok((antes, despues)) if despues < antes => {
                                let ahorro = 100.0 - (despues as f64 / antes as f64 * 100.0);
                                self.aviso = Some(trf!(
                                    "PDF comprimido: de {} a {} ({:.0} % menos).",
                                    "PDF compressed: from {} to {} ({:.0}% less).",
                                    formato_tamano(antes as u64),
                                    formato_tamano(despues as u64),
                                    ahorro
                                ));
                                cerrar = true;
                            }
                            Ok(_) => {
                                self.aviso = Some(
                                    tr!("No se pudo reducir más el tamaño. Se guardó el PDF sin cambios.", "The size could not be reduced further. The PDF was saved unchanged.")
                                        .to_owned(),
                                );
                                cerrar = true;
                            }
                            Err(e) => self.aviso = Some(e),
                        }
                    }
                    if ui.button(tr!("Cerrar", "Close")).clicked() {
                        cerrar = true;
                    }
                });
            });
        if cerrar {
            *abierta = false;
        }
    }

    fn ventana_acerca_de(&mut self, ctx: &Context, pal: &Paleta) {
        if !self.acerca_de {
            return;
        }
        let mut abierta = true;
        egui::Window::new(trf!("Acerca de {}", "About {}", TITULO_APP))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut abierta)
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.add_space(4.0);
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(104.0, 102.0), Sense::hover());
                    self.iconos.dibujar_logo(ctx, ui.painter(), rect);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(TITULO_APP)
                            .font(FontId::new(20.0, tema::familia_seminegrita()))
                            .color(pal.tinta),
                    );
                    ui.label(
                        RichText::new(trf!("Versión {}", "Version {}", VERSION))
                            .font(FontId::new(12.5, FontFamily::Monospace))
                            .color(pal.tinta_suave),
                    );
                });
                ui.add_space(10.0);
                ui.label(descripcion());
                ui.add_space(14.0);
                ui.vertical_centered(|ui| {
                    ui.horizontal(|ui| {
                        if ui.button(tr!("Notas de parches", "Release notes")).clicked() {
                            self.acerca_de = false;
                            self.novedades_abierto = true;
                        }
                        if ui.button(tr!("Cerrar", "Close")).clicked() {
                            self.acerca_de = false;
                        }
                    });
                });
            });
        if !abierta {
            self.acerca_de = false;
        }
    }

    /// Ventana «Notas de parches»: cambios breves de cada version.
    fn ventana_novedades(&mut self, ctx: &Context, pal: &Paleta) {
        if !self.novedades_abierto {
            return;
        }
        let mut abierta = true;
        egui::Window::new(tr!("Notas de parches", "Release notes"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut abierta)
            .show(ctx, |ui| {
                ui.set_width(480.0);
                ui.label(
                    RichText::new(trf!("Versión instalada: {}.", "Installed version: {}.", VERSION))
                        .font(FontId::new(12.5, FontFamily::Monospace))
                        .color(pal.tinta_suave),
                );
                ui.add_space(4.0);
                ScrollArea::vertical()
                    .id_salt("lista_novedades")
                    .max_height(420.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for notas in novedades::NOTAS {
                            ui.label(
                                RichText::new(trf!("Versión {}", "Version {}", notas.version))
                                    .font(FontId::new(16.0, tema::familia_seminegrita()))
                                    .color(pal.tinta),
                            );
                            ui.add_space(4.0);
                            for cambio in notas.cambios() {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("•").color(pal.acento));
                                    ui.add(egui::Label::new(*cambio).wrap());
                                });
                            }
                            ui.add_space(12.0);
                        }
                    });
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    if ui.button(tr!("Cerrar", "Close")).clicked() {
                        self.novedades_abierto = false;
                    }
                });
            });
        if !abierta {
            self.novedades_abierto = false;
        }
    }

    /// Avanza la aparicion y el desvanecido del aviso flotante.
    fn animar_aviso(&mut self, ctx: &Context) {
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let duracion = if self.ajustes.animaciones { 0.18 } else { 0.0 };
        if let Some(texto) = &self.aviso {
            self.aviso_texto = texto.clone();
            if duracion <= 0.0 {
                self.aviso_t = 1.0;
            } else {
                self.aviso_t = (self.aviso_t + dt / duracion).min(1.0);
                ctx.request_repaint();
            }
        } else if self.aviso_t > 0.0 {
            if duracion <= 0.0 {
                self.aviso_t = 0.0;
            } else {
                self.aviso_t = (self.aviso_t - dt / duracion).max(0.0);
                ctx.request_repaint();
            }
        }
    }

    fn toast_aviso(&mut self, ctx: &Context, pal: &Paleta) {
        if self.aviso_t <= 0.001 {
            return;
        }
        let t = self.aviso_t;
        let texto = self.aviso_texto.clone();
        let hay_aviso = self.aviso.is_some();
        let mut cerrar = false;
        egui::Area::new(egui::Id::unique("aviso"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -48.0 + (1.0 - t) * 14.0])
            .show(ctx, |ui| {
                Frame::new()
                    .fill(pal.control.gamma_multiply(t))
                    .stroke(Stroke::new(1.0, pal.acento.gamma_multiply(t)))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&texto).color(pal.tinta.gamma_multiply(t)));
                            if ui.small_button(tr!("Cerrar", "Close")).clicked() && hay_aviso {
                                cerrar = true;
                            }
                        });
                    });
            });
        if cerrar {
            self.aviso = None;
        }
    }

    fn ventana_ajustes(&mut self, ctx: &Context, pal: &Paleta) {
        if !self.ajustes_abierto {
            return;
        }
        let mut abierta = true;
        let mut cambiar = false;
        let mut restablecer = false;
        let mut buscar = false;
        let mut instalar = false;
        egui::Window::new(tr!("Ajustes", "Settings"))
            .open(&mut abierta)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.add_space(4.0);

                ui.label(
                    RichText::new(tr!("Tamaño de la interfaz", "Interface size"))
                        .font(FontId::new(15.0, tema::familia_seminegrita()))
                        .color(pal.tinta),
                );
                ui.label(
                    RichText::new(tr!(
                        "Cambia el tamaño de textos, iconos y controles.",
                        "Change the size of text, icons and controls."
                    ))
                    .small()
                    .color(pal.tinta_suave),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    for tamano in TamanoInterfaz::TODOS {
                        let activo = self.ajustes.tamano == tamano;
                        if ui
                            .add(egui::Button::selectable(activo, tamano.nombre()))
                            .clicked()
                            && !activo
                        {
                            self.ajustes.tamano = tamano;
                            cambiar = true;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(
                    RichText::new(tr!("Idioma", "Language"))
                        .font(FontId::new(15.0, tema::familia_seminegrita()))
                        .color(pal.tinta),
                );
                ui.label(
                    RichText::new(tr!(
                        "Elige el idioma de la interfaz.",
                        "Choose the interface language."
                    ))
                    .small()
                    .color(pal.tinta_suave),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    for idioma in Idioma::TODOS {
                        let activo = self.ajustes.idioma == idioma;
                        if ui
                            .add(egui::Button::selectable(activo, idioma.nombre()))
                            .clicked()
                            && !activo
                        {
                            self.ajustes.idioma = idioma;
                            cambiar = true;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(
                    RichText::new(tr!("Animaciones", "Animations"))
                        .font(FontId::new(15.0, tema::familia_seminegrita()))
                        .color(pal.tinta),
                );
                ui.add_space(4.0);
                if ui
                    .checkbox(
                        &mut self.ajustes.animaciones,
                        tr!("Activar animaciones", "Enable animations"),
                    )
                    .changed()
                {
                    cambiar = true;
                }
                ui.label(
                    RichText::new(tr!(
                        "Transiciones suaves al pasar el cursor, abrir la búsqueda y mostrar avisos.",
                        "Smooth transitions when hovering, opening the search bar and showing notices."
                    ))
                    .small()
                    .color(pal.tinta_suave),
                );

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(
                    RichText::new(tr!("Tema", "Theme"))
                        .font(FontId::new(15.0, tema::familia_seminegrita()))
                        .color(pal.tinta),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    for tema in [Tema::Claro, Tema::Oscuro] {
                        let activo = self.ajustes.tema == tema;
                        if ui
                            .add(egui::Button::selectable(
                                activo,
                                trf!("Tema {}", "{} theme", tema.etiqueta()),
                            ))
                            .clicked()
                            && !activo
                        {
                            self.ajustes.tema = tema;
                            cambiar = true;
                        }
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(
                    RichText::new(tr!("Actualizaciones", "Updates"))
                        .font(FontId::new(15.0, tema::familia_seminegrita()))
                        .color(pal.tinta),
                );
                ui.label(
                    RichText::new(trf!(
                        "Versión instalada: {}.",
                        "Installed version: {}.",
                        actualizacion::VERSION
                    ))
                    .small()
                    .color(pal.tinta_suave),
                );
                ui.add_space(4.0);
                match &self.actualizacion {
                    EstadoActualizacion::Inactivo => {}
                    EstadoActualizacion::Buscando(_) => {
                        ui.label(tr!("Buscando actualizaciones…", "Looking for updates…"));
                    }
                    EstadoActualizacion::Instalando(_) => {
                        ui.label(tr!(
                            "Descargando e instalando la actualización…",
                            "Downloading and installing the update…"
                        ));
                    }
                    EstadoActualizacion::AlDia => {
                        ui.label(tr!(
                            "Ya tienes la última versión.",
                            "You have the latest version."
                        ));
                    }
                    EstadoActualizacion::Error(mensaje) => {
                        ui.label(mensaje);
                    }
                    EstadoActualizacion::Disponible(nueva) => {
                        ui.label(trf!(
                            "Hay una versión nueva: {}.",
                            "A new version is available: {}.",
                            nueva.version
                        ));
                        if let Some(notas) = nueva.notas.as_deref().map(str::trim)
                            && !notas.is_empty()
                        {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(notas).small().color(pal.tinta_suave),
                                )
                                .truncate(),
                            )
                            .on_hover_text(notas);
                        }
                        instalar = ui
                            .button(tr!("Descargar e instalar", "Download and install"))
                            .clicked();
                    }
                }
                let ocupado = matches!(
                    self.actualizacion,
                    EstadoActualizacion::Buscando(_) | EstadoActualizacion::Instalando(_)
                );
                if ui
                    .add_enabled(
                        !ocupado,
                        egui::Button::new(tr!("Buscar actualizaciones", "Check for updates")),
                    )
                    .clicked()
                {
                    buscar = true;
                }
                ui.label(
                    RichText::new(tr!(
                        "La app busca una versión nueva en el servidor de actualizaciones y la instala si existe.",
                        "The app looks for a new version on the update server and installs it if it exists."
                    ))
                    .small()
                    .color(pal.tinta_suave),
                );

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                if ui
                    .button(tr!("Restablecer ajustes", "Reset settings"))
                    .clicked()
                {
                    restablecer = true;
                }
                ui.label(
                    RichText::new(tr!(
                        "Valores originales: tamaño normal, animaciones activadas y tema claro.",
                        "Original values: normal size, animations on and light theme."
                    ))
                    .small()
                    .color(pal.tinta_suave),
                );
            });
        if !abierta {
            self.ajustes_abierto = false;
        }
        if restablecer {
            let idioma = self.ajustes.idioma;
            self.ajustes = Ajustes {
                idioma,
                ..Ajustes::default()
            };
            self.aplicar_ajustes(ctx);
        } else if cambiar {
            self.aplicar_ajustes(ctx);
        }
        if buscar {
            self.actualizacion = actualizacion::iniciar_busqueda();
        }
        if instalar && self.hay_cambios() {
            self.aviso = Some(trf!(
                "Guarda tus cambios antes de instalar la actualización.",
                "Save your changes before installing the update."
            ));
        } else if instalar
            && let EstadoActualizacion::Disponible(nueva) =
                std::mem::take(&mut self.actualizacion)
        {
            self.actualizacion = actualizacion::iniciar_instalacion(nueva);
            ctx.request_repaint();
        }
    }

    /// Aviso «Hay un documento editado de fondo» antes de abrir otro PDF.
    fn ventana_documento_fondo(&mut self, ctx: &Context, pal: &Paleta) {
        let Some(accion) = self.aviso_fondo.clone() else {
            return;
        };
        let nombres = self.editados_de_fondo();
        if nombres.is_empty() {
            self.aviso_fondo = None;
            self.ejecutar(accion, ctx);
            return;
        }
        let mut decision = None;
        egui::Modal::new(egui::Id::unique("documento_fondo"))
            .frame(
                Frame::new()
                    .fill(pal.superficie)
                    .stroke(Stroke::new(1.5, pal.acento))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(
                    RichText::new(tr!(
                        "Hay un documento editado de fondo",
                        "There is an edited document in the background"
                    ))
                    .font(FontId::new(17.0, tema::familia_seminegrita()))
                    .color(pal.tinta),
                );
                ui.add_space(6.0);
                let separador = match idioma::actual() {
                    Idioma::Espanol => "», «",
                    Idioma::Ingles => "”, “",
                };
                let lista = nombres.join(separador);
                let texto = if nombres.len() == 1 {
                    trf!(
                        "«{}» tiene cambios sin guardar de fondo.",
                        "“{}” has unsaved changes in the background.",
                        lista
                    )
                } else {
                    trf!(
                        "«{}» tienen cambios sin guardar de fondo.",
                        "“{}” have unsaved changes in the background.",
                        lista
                    )
                };
                ui.label(texto);
                ui.label(tr!(
                    "Si abres otro documento sin guardar, esos cambios se perderán.",
                    "If you open another document without saving, those changes will be lost."
                ));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(tr!("Guardar", "Save")).color(pal.sobre_acento),
                            )
                            .fill(pal.acento)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        decision = Some(DecisionFondo::Guardar);
                    }
                    if ui.button(tr!("No guardar", "Don't save")).clicked() {
                        decision = Some(DecisionFondo::NoGuardar);
                    }
                    if ui.button(tr!("Cancelar", "Cancel")).clicked() {
                        decision = Some(DecisionFondo::Cancelar);
                    }
                });
            });
        match decision {
            Some(DecisionFondo::Guardar) => {
                if self.guardar_todo_editado() {
                    self.aviso_fondo = None;
                    self.ejecutar(accion, ctx);
                }
            }
            Some(DecisionFondo::NoGuardar) => {
                if self.en_menu {
                    self.editor.limpiar();
                }
                for doc in &mut self.fondo {
                    if doc.editor.modificado {
                        doc.editor.limpiar();
                    }
                }
                self.aviso_fondo = None;
                self.ejecutar(accion, ctx);
            }
            Some(DecisionFondo::Cancelar) => self.aviso_fondo = None,
            None => {}
        }
    }

    fn ventana_cambios_sin_guardar(&mut self, ctx: &Context, pal: &Paleta) {
        let Some(accion) = self.pendiente.clone() else {
            return;
        };
        let (nombre, varios) = match &accion {
            AccionPendiente::CerrarPestana(id) => (self.nombre_pestana(*id), false),
            AccionPendiente::Salir => {
                let mut nombres = Vec::new();
                if self.visor.is_some()
                    && self.editor.modificado
                    && let Some(v) = self.visor.as_ref()
                {
                    nombres.push(v.nombre.clone());
                }
                for d in &self.fondo {
                    if d.editor.modificado {
                        nombres.push(d.visor.nombre.clone());
                    }
                }
                if nombres.len() == 1 {
                    (nombres.remove(0), false)
                } else {
                    (nombres.join(", "), true)
                }
            }
            _ => (
                self.visor
                    .as_ref()
                    .map(|v| v.nombre.clone())
                    .unwrap_or_else(|| tr!("el documento", "the document").to_owned()),
                false,
            ),
        };
        let mut decision = None;
        egui::Modal::new(egui::Id::unique("cambios_sin_guardar"))
            .frame(
                Frame::new()
                    .fill(pal.superficie)
                    .stroke(Stroke::new(1.5, pal.acento))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.set_width(400.0);
                ui.label(
                    RichText::new(tr!("Cambios sin guardar", "Unsaved changes"))
                        .font(FontId::new(17.0, tema::familia_seminegrita()))
                        .color(pal.tinta),
                );
                ui.add_space(6.0);
                if varios {
                    ui.label(trf!(
                        "Estos documentos tienen cambios sin guardar: {}.",
                        "These documents have unsaved changes: {}.",
                        nombre
                    ));
                } else {
                    ui.label(trf!(
                        "«{}» tiene cambios sin guardar.",
                        "“{}” has unsaved changes.",
                        nombre
                    ));
                }
                ui.label(tr!(
                    "Si continúas sin guardar, los cambios se perderán.",
                    "If you continue without saving, the changes will be lost."
                ));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(tr!("Guardar", "Save")).color(pal.sobre_acento),
                            )
                            .fill(pal.acento)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        decision = Some(DecisionCambios::Guardar);
                    }
                    if ui
                        .button(tr!("Descartar cambios", "Discard changes"))
                        .clicked()
                    {
                        decision = Some(DecisionCambios::Descartar);
                    }
                    if ui.button(tr!("Cancelar", "Cancel")).clicked() {
                        decision = Some(DecisionCambios::Cancelar);
                    }
                });
            });
        match decision {
            Some(DecisionCambios::Guardar) => {
                let guardado = match &accion {
                    AccionPendiente::Salir => self.guardar_todo_editado(),
                    AccionPendiente::CerrarPestana(id) => self.guardar_pestana(*id),
                    _ => self.guardar(),
                };
                if guardado {
                    self.pendiente = None;
                    self.ejecutar(accion, ctx);
                }
            }
            Some(DecisionCambios::Descartar) => {
                self.pendiente = None;
                self.ejecutar(accion, ctx);
            }
            Some(DecisionCambios::Cancelar) => self.pendiente = None,
            None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sondear_actualizacion(&ctx);
        self.sondear_fuentes(&ctx);
        self.recordar_ventana(&ctx);
        let pal = self.paleta();
        if ctx.input(|i| i.viewport().close_requested())
            && !self.salir_confirmado
            && self.hay_cambios()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pendiente = Some(AccionPendiente::Salir);
        }
        let visible = self.visor.is_some() && !self.en_menu;
        if self.pendiente.is_none() && self.aviso_fondo.is_none() {
            self.arrastrar_y_soltar(&ctx);
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
                self.elegir_pdf(&ctx);
            }
            if visible
                && ctx.input_mut(|i| {
                    i.consume_key(
                        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                        egui::Key::S,
                    )
                })
            {
                self.guardar_como();
            } else if visible
                && ctx
                    .input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S))
            {
                self.guardar();
            }
            if visible
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F))
            {
                self.abrir_busqueda();
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
                self.ajustes_abierto = true;
            }
        }
        if visible
            && self.busqueda.visible
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.cerrar_busqueda();
        }
        self.atajos(&ctx);

        let borde = Stroke::new(1.0, pal.borde);
        egui::Panel::top("barra_superior")
            .frame(
                Frame::new()
                    .fill(pal.superficie)
                    .stroke(borde)
                    .inner_margin(egui::Margin::symmetric(14, 6)),
            )
            .exact_size(44.0)
            .show(ui, |ui| self.barra_superior(&ctx, ui, &pal));

        if !self.orden.is_empty() {
            egui::Panel::top("pestanas")
                .frame(
                    Frame::new()
                        .fill(pal.superficie)
                        .stroke(borde)
                        .inner_margin(egui::Margin::symmetric(10, 3)),
                )
                .exact_size(36.0)
                .show(ui, |ui| self.barra_pestanas(&ctx, ui));
        }

        // La barra de busqueda aparece y desaparece con una animacion de tamano y opacidad.
        let t_busqueda =
            ctx.animate_bool(egui::Id::unique("busqueda_visible"), self.busqueda.visible && visible);
        if t_busqueda > 0.001 {
            egui::Panel::top("barra_busqueda")
                .frame(
                    Frame::new()
                        .fill(pal.superficie)
                        .stroke(borde)
                        .inner_margin(egui::Margin::symmetric(14, 3)),
                )
                .exact_size(36.0 * t_busqueda)
                .show(ui, |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    ui.multiply_opacity(t_busqueda);
                    self.barra_busqueda(ui, &pal);
                });
        }

        egui::Panel::bottom("barra_estado")
            .frame(
                Frame::new()
                    .fill(pal.superficie)
                    .stroke(borde)
                    .inner_margin(egui::Margin::symmetric(14, 4)),
            )
            .exact_size(32.0)
            .show(ui, |ui| self.barra_estado(ui, &pal));

        if visible {
            egui::Panel::left("herramientas")
                .resizable(false)
                .exact_size(56.0)
                .frame(
                    Frame::new()
                        .fill(pal.superficie)
                        .stroke(borde)
                        .inner_margin(egui::Margin::symmetric(6, 8)),
                )
                .show(ui, |ui| self.barra_herramientas(ui, &pal));

            egui::Panel::left("miniaturas")
                .resizable(true)
                .default_size(158.0)
                .size_range(130.0..=240.0)
                .frame(
                    Frame::new()
                        .fill(pal.superficie)
                        .stroke(borde)
                        .inner_margin(egui::Margin::symmetric(6, 8)),
                )
                .show(ui, |ui| self.panel_miniaturas(&ctx, ui, &pal));

            if self.editor.seleccionado.is_some() {
                egui::Panel::right("propiedades")
                    .resizable(false)
                    .exact_size(272.0)
                    .frame(Frame::new().fill(pal.superficie).stroke(borde))
                    .show(ui, |ui| self.panel_propiedades(ui, &pal));
            }
        }

        egui::CentralPanel::default_margins()
            .frame(Frame::new().fill(pal.fondo).stroke(borde))
            .show(ui, |ui| {
                if visible {
                    self.vista_documento(&ctx, ui, &pal);
                } else {
                    self.pantalla_vacia(ui, &pal);
                }
            });

        self.capa_soltar(&ctx, &pal);
        if visible {
            self.ventana_firma(&ctx, &pal);
        }
        // Las herramientas eligen su propio PDF: tambien funcionan desde el menu.
        self.ventanas_herramientas(&ctx, &pal);
        self.ventana_ajustes(&ctx, &pal);
        self.ventana_acerca_de(&ctx, &pal);
        self.ventana_novedades(&ctx, &pal);
        self.animar_aviso(&ctx);
        self.toast_aviso(&ctx, &pal);
        self.ventana_cambios_sin_guardar(&ctx, &pal);
        self.ventana_documento_fondo(&ctx, &pal);
    }
}

/// Boton cuadrado de la barra superior con un icono SVG.
/// Siempre mide lo mismo y no cambia de forma.
fn boton_icono(
    iconos: &mut iconos::Iconos,
    ctx: &Context,
    ui: &mut Ui,
    pal: &Paleta,
    icono: iconos::Icono,
    ayuda: &str,
) -> bool {
    let (rect, respuesta) = ui.allocate_exact_size(vec2(32.0, 30.0), Sense::click());
    let t_hover = ctx.animate_bool(respuesta.id.with("hover"), respuesta.hovered());
    let pintor = ui.painter().clone();
    if t_hover > 0.001 {
        pintor.rect_filled(
            rect,
            egui::CornerRadius::same(6),
            pal.control_hover.gamma_multiply(t_hover),
        );
    }
    let icono_rect = Rect::from_center_size(rect.center(), Vec2::splat(20.0));
    iconos.dibujar(ctx, &pintor, icono_rect, icono, pal.tinta);
    let respuesta = respuesta.on_hover_text(ayuda);
    if respuesta.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    respuesta.clicked()
}

/// Cursor que indica la direccion de la esquina que se arrastra.
fn cursor_esquina(esquina: Esquina) -> egui::CursorIcon {
    use crate::edicion::Esquina::*;
    match esquina {
        InferiorIzquierda | SuperiorDerecha => egui::CursorIcon::ResizeNeSw,
        SuperiorIzquierda | InferiorDerecha => egui::CursorIcon::ResizeNwSe,
    }
}

/// Mezcla dos colores: 0 da `a` y 1 da `b`.
fn mezclar(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}

fn linea_en(lineas: &[LineaTexto], p: Pos2) -> Option<&LineaTexto> {
    lineas.iter().find(|l| {
        p.x >= l.x - 2.0 && p.x <= l.x + l.ancho + 2.0 && p.y >= l.y - 1.0 && p.y <= l.y + l.alto + 1.0
    })
}

/// Formatea un tamano en bytes con el separador decimal del idioma actual.
pub fn formato_tamano(bytes: u64) -> String {
    let separador = match idioma::actual() {
        Idioma::Espanol => ",",
        Idioma::Ingles => ".",
    };
    formato_tamano_con(bytes, separador)
}

/// Formatea un tamano en bytes usando `separador` como marca decimal.
fn formato_tamano_con(bytes: u64, separador: &str) -> String {
    const KB: f64 = 1024.0;
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let kb = bytes as f64 / KB;
    if kb < 1024.0 {
        return format!("{kb:.0} KB");
    }
    let mb = kb / 1024.0;
    if mb < 1024.0 {
        return format!("{mb:.1} MB").replace('.', separador);
    }
    format!("{:.2} GB", mb / 1024.0).replace('.', separador)
}

/// Texto de una pestana: recorta el nombre del archivo para que nunca se vea
/// completo. El nombre completo aparece al pasar el cursor.
fn texto_pestana(nombre: &str, editado: bool) -> String {
    const MAX: usize = 17;
    let recortado = if nombre.chars().count() > MAX {
        let mut corto: String = nombre.chars().take(MAX - 1).collect();
        corto.push('…');
        corto
    } else {
        nombre.to_owned()
    };
    if editado {
        format!("{recortado} •")
    } else {
        recortado
    }
}

/// Nombre de archivo sin extension, para sugerir nombres de salida.
fn nombre_base(nombre: &str) -> String {
    Path::new(nombre)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tr!("documento", "document").to_owned())
}

/// Rectangulo donde cabe una imagen de tamano `tam` sin deformarse, centrada en `rect`.
fn rect_ajustado(rect: Rect, tam: [usize; 2]) -> Rect {
    let (tw, th) = (tam[0].max(1) as f32, tam[1].max(1) as f32);
    let escala = (rect.width() / tw).min(rect.height() / th);
    let tam = vec2(tw * escala, th * escala);
    Rect::from_center_size(rect.center(), tam)
}

/// Posiciones (x, ancho) en puntos PDF de cada aparicion de `consulta` dentro
/// de una linea, sin distinguir mayusculas. El ancho se reparte segun el numero
/// de caracteres de la linea.
fn coincidencias_en_linea(linea: &LineaTexto, consulta: &str) -> Vec<(f32, f32)> {
    let mut salida = Vec::new();
    let consulta = consulta.trim().to_lowercase();
    if consulta.is_empty() {
        return salida;
    }
    let texto = linea.texto.to_lowercase();
    let total = texto.chars().count().max(1) as f32;
    let mut desde = 0;
    while let Some(pos) = texto[desde..].find(&consulta) {
        let inicio = desde + pos;
        let fin = inicio + consulta.len();
        let c0 = texto[..inicio].chars().count() as f32;
        let c1 = texto[..fin].chars().count() as f32;
        let x = linea.x + linea.ancho * (c0 / total);
        let ancho = (linea.ancho * ((c1 - c0) / total)).max(1.0);
        salida.push((x, ancho));
        desde = fin;
        if desde >= texto.len() {
            break;
        }
    }
    salida
}

fn es_pdf(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn formato_tamano_usa_coma_en_espanol_y_punto_en_ingles() {
        assert_eq!(formato_tamano_con(512, ","), "512 B");
        assert_eq!(formato_tamano_con(2048, ","), "2 KB");
        assert_eq!(formato_tamano_con(4_696_248, ","), "4,5 MB");
        assert_eq!(formato_tamano_con(2_147_483_648, ","), "2,00 GB");
        assert_eq!(formato_tamano_con(4_696_248, "."), "4.5 MB");
        assert_eq!(formato_tamano_con(2_147_483_648, "."), "2.00 GB");
    }

    #[test]
    fn la_pestana_recorta_el_nombre_largo() {
        assert_eq!(texto_pestana("informe.pdf", false), "informe.pdf");
        let nombre = "Dialnet-Estimulacion-Cognitiva-2026.pdf";
        let largo = texto_pestana(nombre, false);
        assert_eq!(largo.chars().count(), 17, "nombre inesperado: {largo}");
        assert!(largo.ends_with('…'));
        assert_ne!(largo, nombre);
        assert_eq!(texto_pestana("informe.pdf", true), "informe.pdf •");
    }

    #[test]
    fn extension_pdf_sin_importar_mayusculas() {
        assert!(es_pdf(Path::new("C:/docs/contrato.PDF")));
        assert!(es_pdf(Path::new("C:/docs/contrato.pdf")));
        assert!(!es_pdf(Path::new("C:/docs/foto.png")));
        assert!(!es_pdf(Path::new("C:/docs/sin_extension")));
    }

    #[test]
    fn coordenadas_pdf_y_pantalla_son_inversas() {
        let mapa = Mapa {
            rect: Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 600.0)),
            alto_pt: 300.0,
            zoom: 2.0,
        };
        let s = mapa.a_pantalla(30.0, 250.0);
        let p = mapa.a_pdf(s);
        assert!((p.x - 30.0).abs() < 0.001);
        assert!((p.y - 250.0).abs() < 0.001);
        assert!((s.y - 150.0).abs() < 0.001);
    }

    #[test]
    fn encuentra_coincidencias_sin_distinguir_mayusculas() {
        let linea = LineaTexto {
            x: 50.0,
            y: 100.0,
            ancho: 140.0,
            alto: 12.0,
            tamano: 12.0,
            texto: "Hola hola HOLA".to_owned(),
        };
        let pos = coincidencias_en_linea(&linea, "hola");
        assert_eq!(pos.len(), 3);
        assert!((pos[0].0 - 50.0).abs() < 0.01);
        assert!((pos[1].0 - (50.0 + 140.0 * 5.0 / 14.0)).abs() < 0.01);
        assert!((pos[2].0 - (50.0 + 140.0 * 10.0 / 14.0)).abs() < 0.01);
        assert!((pos[0].1 - 140.0 * 4.0 / 14.0).abs() < 0.01);
        assert!(coincidencias_en_linea(&linea, "adios").is_empty());
        assert!(coincidencias_en_linea(&linea, "   ").is_empty());
    }

    #[test]
    fn encuentra_la_linea_bajo_el_puntero() {
        let lineas = vec![LineaTexto {
            x: 50.0,
            y: 100.0,
            ancho: 100.0,
            alto: 12.0,
            tamano: 12.0,
            texto: "Hola".to_owned(),
        }];
        assert!(linea_en(&lineas, pos2(80.0, 106.0)).is_some());
        assert!(linea_en(&lineas, pos2(10.0, 106.0)).is_none());
    }
}
