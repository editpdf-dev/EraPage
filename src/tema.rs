use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke, TextStyle,
};

use crate::edicion::Fuente;
use crate::tr;

/// Tema visual de la app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tema {
    Claro,
    Oscuro,
}

impl Tema {
    /// Clave que se guarda en el archivo de ajustes.
    pub fn clave(self) -> &'static str {
        match self {
            Self::Claro => "claro",
            Self::Oscuro => "oscuro",
        }
    }

    /// Nombre visible en el idioma actual.
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Claro => tr!("Claro", "Light"),
            Self::Oscuro => tr!("Oscuro", "Dark"),
        }
    }

    pub fn de_clave(texto: &str) -> Option<Self> {
        match texto {
            "claro" => Some(Self::Claro),
            "oscuro" => Some(Self::Oscuro),
            _ => None,
        }
    }
}

/// Colores de la app: papel neutro con bordes y acentos morados.
#[derive(Clone, Copy)]
pub struct Paleta {
    /// Fondo de la mesa (detras del documento).
    pub fondo: Color32,
    /// Superficie de barras y paneles.
    pub superficie: Color32,
    /// Fondo de campos y controles en reposo.
    pub control: Color32,
    /// Fondo de controles con el cursor encima.
    pub control_hover: Color32,
    /// Fondo de controles pulsados.
    pub control_activo: Color32,
    /// Lineas y bordes.
    pub borde: Color32,
    /// Bordes resaltados.
    pub borde_fuerte: Color32,
    /// Texto principal.
    pub tinta: Color32,
    /// Texto secundario.
    pub tinta_suave: Color32,
    /// Acento morado de botones y resaltados.
    pub acento: Color32,
    /// Acento con el cursor encima.
    pub acento_hover: Color32,
    /// Texto sobre el acento.
    pub sobre_acento: Color32,
    /// Sombra de ventanas flotantes.
    pub sombra: Color32,
}

impl Paleta {
    pub fn de(tema: Tema) -> Self {
        match tema {
            Tema::Claro => Self {
                fondo: Color32::from_rgb(0xF3, 0xEF, 0xFA),
                superficie: Color32::from_rgb(0xFB, 0xF9, 0xFF),
                control: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                control_hover: Color32::from_rgb(0xED, 0xE5, 0xFB),
                control_activo: Color32::from_rgb(0xE0, 0xD2, 0xF7),
                borde: Color32::from_rgb(0xC4, 0xB0, 0xE8),
                borde_fuerte: Color32::from_rgb(0x8E, 0x62, 0xD9),
                tinta: Color32::from_rgb(0x21, 0x18, 0x30),
                tinta_suave: Color32::from_rgb(0x6B, 0x5F, 0x80),
                acento: Color32::from_rgb(0x7B, 0x3F, 0xE4),
                acento_hover: Color32::from_rgb(0x68, 0x2B, 0xD1),
                sobre_acento: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                sombra: Color32::from_rgba_premultiplied(0x2A, 0x16, 0x4A, 0x30),
            },
            Tema::Oscuro => Self {
                fondo: Color32::from_rgb(0x14, 0x10, 0x1D),
                superficie: Color32::from_rgb(0x1C, 0x16, 0x29),
                control: Color32::from_rgb(0x25, 0x1D, 0x35),
                control_hover: Color32::from_rgb(0x30, 0x25, 0x45),
                control_activo: Color32::from_rgb(0x3B, 0x2D, 0x56),
                borde: Color32::from_rgb(0x4F, 0x3C, 0x78),
                borde_fuerte: Color32::from_rgb(0x9A, 0x7B, 0xE6),
                tinta: Color32::from_rgb(0xF2, 0xED, 0xFC),
                tinta_suave: Color32::from_rgb(0xA9, 0x9C, 0xC4),
                acento: Color32::from_rgb(0xA2, 0x74, 0xF7),
                acento_hover: Color32::from_rgb(0xB9, 0x92, 0xFF),
                sobre_acento: Color32::from_rgb(0x16, 0x10, 0x1F),
                sombra: Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 0x70),
            },
        }
    }
}

const PLEX: &str = "plex";
const PLEX_MEDIA: &str = "plex medium";
const PLEX_SEMINEGRITA: &str = "plex seminegrita";

const PDF_SANS: &str = "pdf sans";
const PDF_SANS_NEGRITA: &str = "pdf sans negrita";
const PDF_SERIF: &str = "pdf serif";
const PDF_SERIF_NEGRITA: &str = "pdf serif negrita";
const PDF_MONO: &str = "pdf mono";
const PDF_MONO_NEGRITA: &str = "pdf mono negrita";

/// Nombre de la familia de una fuente del dispositivo en la vista previa.
fn nombre_personalizado(indice: u32) -> String {
    format!("EP personalizada {indice}")
}

/// Familia para la vista previa del texto editado.
/// Liberation Sans, Serif y Mono tienen las mismas metricas que Helvetica, Times y Courier,
/// que son las fuentes con las que se escribe el PDF guardado.
/// Las fuentes del dispositivo usan su propio archivo, igual que en el PDF.
pub fn familia_pdf(fuente: Fuente, negrita: bool) -> FontFamily {
    let nombre = match (fuente, negrita) {
        (Fuente::Sans, false) => PDF_SANS.to_owned(),
        (Fuente::Sans, true) => PDF_SANS_NEGRITA.to_owned(),
        (Fuente::Serif, false) => PDF_SERIF.to_owned(),
        (Fuente::Serif, true) => PDF_SERIF_NEGRITA.to_owned(),
        (Fuente::Mono, false) => PDF_MONO.to_owned(),
        (Fuente::Mono, true) => PDF_MONO_NEGRITA.to_owned(),
        (Fuente::Dispositivo(indice), _) => nombre_personalizado(indice),
    };
    FontFamily::Name(Arc::from(nombre.as_str()))
}

/// Fuentes del dispositivo cargadas para la vista previa, por indice.
static PERSONALIZADAS: Mutex<Vec<(u32, Arc<FontData>)>> = Mutex::new(Vec::new());

/// Agrega una fuente del dispositivo a la vista previa y vuelve a aplicar las fuentes.
pub fn registrar_fuente(ctx: &egui::Context, indice: u32, bytes: &[u8]) {
    {
        let mut lista = match PERSONALIZADAS.lock() {
            Ok(lista) => lista,
            Err(error) => error.into_inner(),
        };
        if lista.iter().any(|(i, _)| *i == indice) {
            return;
        }
        lista.push((indice, Arc::new(FontData::from_owned(bytes.to_vec()))));
    }
    ctx.set_fonts(definiciones());
}

/// Carga la fuente del dispositivo en la vista previa si aun no estaba.
pub fn asegurar_fuente(ctx: &egui::Context, indice: u32) {
    let cargada = match PERSONALIZADAS.lock() {
        Ok(lista) => lista.iter().any(|(i, _)| *i == indice),
        Err(error) => error.into_inner().iter().any(|(i, _)| *i == indice),
    };
    if cargada {
        return;
    }
    if let Ok(datos) = crate::fuentes::datos(indice) {
        registrar_fuente(ctx, indice, &datos);
    }
}

pub fn familia_media() -> FontFamily {
    FontFamily::Name(Arc::from(PLEX_MEDIA))
}

pub fn familia_seminegrita() -> FontFamily {
    FontFamily::Name(Arc::from(PLEX_SEMINEGRITA))
}

/// Arma las fuentes de la interfaz: IBM Plex y Liberation incluidas en el ejecutable,
/// mas las fuentes del dispositivo ya cargadas para la vista previa.
fn definiciones() -> FontDefinitions {
    let mut fuentes = FontDefinitions::default();
    let respaldo_prop = fuentes
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let respaldo_mono = fuentes
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut anadir = |nombre: &str, datos: &'static [u8]| {
        fuentes
            .font_data
            .insert(nombre.to_owned(), Arc::new(FontData::from_static(datos)));
    };
    anadir(
        "IBMPlexSans-Regular",
        include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf"),
    );
    anadir(
        "IBMPlexSans-Medium",
        include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf"),
    );
    anadir(
        "IBMPlexSans-SemiBold",
        include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    );
    anadir(
        "IBMPlexMono-Regular",
        include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf"),
    );
    anadir(
        "LiberationSans-Regular",
        include_bytes!("../assets/fonts/LiberationSans-Regular.ttf"),
    );
    anadir(
        "LiberationSans-Bold",
        include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"),
    );
    anadir(
        "LiberationSerif-Regular",
        include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf"),
    );
    anadir(
        "LiberationSerif-Bold",
        include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf"),
    );
    anadir(
        "LiberationMono-Regular",
        include_bytes!("../assets/fonts/LiberationMono-Regular.ttf"),
    );
    anadir(
        "LiberationMono-Bold",
        include_bytes!("../assets/fonts/LiberationMono-Bold.ttf"),
    );

    let unir = |primero: Vec<&str>, respaldo: &Vec<String>| -> Vec<String> {
        let mut salida: Vec<String> = primero.into_iter().map(str::to_owned).collect();
        for nombre in respaldo {
            if !salida.contains(nombre) {
                salida.push(nombre.clone());
            }
        }
        salida
    };

    fuentes.families.insert(
        FontFamily::Proportional,
        unir(vec!["IBMPlexSans-Regular"], &respaldo_prop),
    );
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PLEX)),
        unir(vec!["IBMPlexSans-Regular"], &respaldo_prop),
    );
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PLEX_MEDIA)),
        unir(vec!["IBMPlexSans-Medium", "IBMPlexSans-Regular"], &respaldo_prop),
    );
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PLEX_SEMINEGRITA)),
        unir(vec!["IBMPlexSans-SemiBold", "IBMPlexSans-Regular"], &respaldo_prop),
    );
    fuentes.families.insert(
        FontFamily::Monospace,
        unir(vec!["IBMPlexMono-Regular"], &respaldo_mono),
    );

    // Familias de la vista previa del PDF (metricas de Helvetica, Times y Courier).
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PDF_SANS)),
        unir(vec!["LiberationSans-Regular"], &respaldo_prop),
    );
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PDF_SANS_NEGRITA)),
        unir(vec!["LiberationSans-Bold", "LiberationSans-Regular"], &respaldo_prop),
    );
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PDF_SERIF)),
        unir(vec!["LiberationSerif-Regular"], &respaldo_prop),
    );
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PDF_SERIF_NEGRITA)),
        unir(vec!["LiberationSerif-Bold", "LiberationSerif-Regular"], &respaldo_prop),
    );
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PDF_MONO)),
        unir(vec!["LiberationMono-Regular"], &respaldo_mono),
    );
    fuentes.families.insert(
        FontFamily::Name(Arc::from(PDF_MONO_NEGRITA)),
        unir(vec!["LiberationMono-Bold", "LiberationMono-Regular"], &respaldo_mono),
    );

    // Fuentes del dispositivo cargadas para la vista previa del texto editado.
    let respaldo_custom = fuentes
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let cargadas = match PERSONALIZADAS.lock() {
        Ok(lista) => lista.clone(),
        Err(error) => error.into_inner().clone(),
    };
    for (indice, datos) in cargadas {
        let clave = nombre_personalizado(indice);
        fuentes.font_data.insert(clave.clone(), datos);
        fuentes.families.insert(
            FontFamily::Name(Arc::from(clave.as_str())),
            unir(vec![clave.as_str()], &respaldo_custom),
        );
    }
    fuentes
}

/// Carga las fuentes IBM Plex incluidas en el ejecutable.
pub fn instalar_fuentes(ctx: &egui::Context) {
    ctx.set_fonts(definiciones());
}

/// Duracion de las transiciones de la interfaz, en segundos.
const TIEMPO_ANIMACION: f32 = 0.16;

/// Aplica colores, formas, tipografia y animaciones del tema.
pub fn aplicar(ctx: &egui::Context, tema: Tema, animaciones: bool) {
    let pal = Paleta::de(tema);
    let tiempo = if animaciones { TIEMPO_ANIMACION } else { 0.0 };

    let mut estilo = (*ctx.style_of(egui::Theme::Light)).clone();
    let proporcional = FontFamily::Proportional;
    let seminegrita = familia_seminegrita();
    let media = familia_media();

    estilo.text_styles.insert(
        TextStyle::Heading,
        FontId::new(22.0, seminegrita.clone()),
    );
    estilo
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.5, proporcional.clone()));
    estilo
        .text_styles
        .insert(TextStyle::Button, FontId::new(14.0, media.clone()));
    estilo
        .text_styles
        .insert(TextStyle::Small, FontId::new(12.5, proporcional.clone()));
    estilo.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.5, FontFamily::Monospace),
    );

    estilo.animation_time = tiempo;
    estilo.spacing.item_spacing = egui::vec2(8.0, 6.0);
    estilo.spacing.button_padding = egui::vec2(12.0, 6.0);
    estilo.spacing.interact_size.y = 30.0;
    estilo.spacing.menu_margin = egui::Margin::same(6);
    estilo.spacing.window_margin = egui::Margin::same(16);

    let mut visual = if tema == Tema::Claro {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    visual.override_text_color = Some(pal.tinta);
    visual.panel_fill = pal.fondo;
    visual.window_fill = pal.superficie;
    visual.extreme_bg_color = pal.control;
    visual.faint_bg_color = pal.superficie;
    visual.window_stroke = Stroke::new(1.2, pal.borde_fuerte);
    visual.window_corner_radius = egui::CornerRadius::same(10);
    visual.menu_corner_radius = egui::CornerRadius::same(8);
    visual.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: pal.sombra,
    };
    visual.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: pal.sombra,
    };
    visual.selection.bg_fill = pal.acento.gamma_multiply(0.22);
    visual.selection.stroke = Stroke::new(1.0, pal.acento);
    visual.hyperlink_color = pal.acento;

    let radio = egui::CornerRadius::same(6);
    visual.widgets.noninteractive.bg_fill = pal.fondo;
    visual.widgets.noninteractive.weak_bg_fill = pal.superficie;
    visual.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.borde);
    visual.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.tinta);
    visual.widgets.noninteractive.corner_radius = radio;

    visual.widgets.inactive.bg_fill = pal.control;
    visual.widgets.inactive.weak_bg_fill = pal.control;
    visual.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.borde);
    visual.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.tinta);
    visual.widgets.inactive.corner_radius = radio;

    visual.widgets.hovered.bg_fill = pal.control_hover;
    visual.widgets.hovered.weak_bg_fill = pal.control_hover;
    visual.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.borde_fuerte);
    visual.widgets.hovered.fg_stroke = Stroke::new(1.5, pal.tinta);
    visual.widgets.hovered.corner_radius = radio;

    visual.widgets.active.bg_fill = pal.control_activo;
    visual.widgets.active.weak_bg_fill = pal.control_activo;
    visual.widgets.active.bg_stroke = Stroke::new(1.0, pal.acento);
    visual.widgets.active.fg_stroke = Stroke::new(1.5, pal.tinta);
    visual.widgets.active.corner_radius = radio;

    visual.widgets.open.bg_fill = pal.control_hover;
    visual.widgets.open.weak_bg_fill = pal.control_hover;
    visual.widgets.open.bg_stroke = Stroke::new(1.0, pal.borde_fuerte);
    visual.widgets.open.fg_stroke = Stroke::new(1.0, pal.tinta);
    visual.widgets.open.corner_radius = radio;

    estilo.visuals = visual;
    match tema {
        Tema::Claro => {
            ctx.set_style_of(egui::Theme::Light, estilo);
            ctx.set_theme(egui::ThemePreference::Light);
        }
        Tema::Oscuro => {
            ctx.set_style_of(egui::Theme::Dark, estilo);
            ctx.set_theme(egui::ThemePreference::Dark);
        }
    }
    // animate_bool lee el tiempo del estilo global: se aplica a todos los estilos.
    ctx.all_styles_mut(|estilo| estilo.animation_time = tiempo);
}
