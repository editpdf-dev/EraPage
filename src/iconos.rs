//! Iconos de la interfaz a partir de los SVG de `assets/iconos-svg`
//! (Font Awesome Free). Cada icono se convierte a una textura con el color
//! pedido y se guarda en cache.

use std::collections::HashMap;

use eframe::egui::{
    Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, pos2,
};

use crate::edicion::Herramienta;

/// Iconos SVG disponibles en la app.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icono {
    Luna,
    Sol,
    Mano,
    Pluma,
    Cursor,
    Texto,
    Imagen,
    Descargar,
    Quitar,
    Engranaje,
}

impl Icono {
    fn svg(self) -> &'static str {
        match self {
            Icono::Luna => include_str!("../assets/iconos-svg/moon-solid-full.svg"),
            Icono::Sol => include_str!("../assets/iconos-svg/sun-solid-full.svg"),
            Icono::Mano => include_str!("../assets/iconos-svg/hand-solid-full.svg"),
            Icono::Pluma => include_str!("../assets/iconos-svg/pen-nib-solid-full.svg"),
            Icono::Cursor => include_str!("../assets/iconos-svg/i-cursor-solid-full.svg"),
            Icono::Texto => include_str!("../assets/iconos-svg/Text.svg"),
            Icono::Imagen => include_str!("../assets/iconos-svg/image-regular-full.svg"),
            Icono::Descargar => include_str!("../assets/iconos-svg/download-solid-full.svg"),
            Icono::Quitar => include_str!("../assets/iconos-svg/circle-xmark-solid-full.svg"),
            Icono::Engranaje => include_str!("../assets/iconos-svg/gear-solid-full.svg"),
        }
    }

    fn nombre(self) -> &'static str {
        match self {
            Icono::Luna => "luna",
            Icono::Sol => "sol",
            Icono::Mano => "mano",
            Icono::Pluma => "pluma",
            Icono::Cursor => "cursor",
            Icono::Texto => "texto",
            Icono::Imagen => "imagen",
            Icono::Descargar => "descargar",
            Icono::Quitar => "quitar",
            Icono::Engranaje => "engranaje",
        }
    }
}

/// Texturas de iconos ya convertidos, por icono, color y tamano en pixeles.
#[derive(Default)]
pub struct Iconos {
    texturas: HashMap<(Icono, [u8; 3], u32), TextureHandle>,
    /// Mascota de EraPage a color, para la pantalla de inicio y «Acerca de».
    logo: Option<TextureHandle>,
}

impl Iconos {
    /// Dibuja un icono SVG ocupando `rect` con el color indicado.
    pub fn dibujar(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        rect: Rect,
        icono: Icono,
        color: Color32,
    ) {
        let lado = rect.width().min(rect.height());
        let px = (lado * ctx.pixels_per_point()).round().clamp(16.0, 256.0) as u32;
        let clave = (icono, [color.r(), color.g(), color.b()], px);
        if let std::collections::hash_map::Entry::Vacant(hueco) = self.texturas.entry(clave)
            && let Some(textura) = convertir(ctx, icono, color, px)
        {
            hueco.insert(textura);
        }
        if let Some(textura) = self.texturas.get(&clave) {
            painter.image(
                textura.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}

impl Iconos {
    /// Dibuja la mascota de EraPage (SVG a color) ocupando `rect`.
    pub fn dibujar_logo(&mut self, ctx: &Context, painter: &Painter, rect: Rect) {
        if self.logo.is_none() {
            self.logo = cargar_logo(ctx);
        }
        if let Some(textura) = &self.logo {
            painter.image(
                textura.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}

/// Convierte la mascota SVG de EraPage a una textura a color de 256 px de ancho.
fn cargar_logo(ctx: &Context) -> Option<TextureHandle> {
    let fuente = include_str!("../assets/erapage-logo.svg");
    let opciones = resvg::usvg::Options::default();
    let resolvers = resvg::usvg::Resolvers::default();
    let arbol = resvg::usvg::Tree::from_str(fuente, &opciones, &resolvers).ok()?;
    let ancho = 256u32;
    let proporcion = arbol.size().height() / arbol.size().width().max(1.0);
    let alto = (ancho as f32 * proporcion).round().max(1.0) as u32;
    let mut mapa = resvg::tiny_skia::Pixmap::new(ancho, alto)?;
    let escala = ancho as f32 / arbol.size().width().max(1.0);
    resvg::render(
        &arbol,
        resvg::tiny_skia::Transform::from_scale(escala, escala),
        &mut mapa.as_mut(),
    );
    let imagen = ColorImage::from_rgba_premultiplied([ancho as usize, alto as usize], mapa.data());
    Some(ctx.load_texture("logo-erapage", imagen, TextureOptions::LINEAR))
}

/// Texto del SVG con el relleno negro cambiado por `color`.
fn fuente_con_color(icono: Icono, color: Color32) -> String {
    icono.svg().replace(
        "<path ",
        &format!(
            "<path fill=\"#{:02X}{:02X}{:02X}\" ",
            color.r(),
            color.g(),
            color.b()
        ),
    )
}

/// Convierte un SVG a textura con el color pedido.
fn convertir(ctx: &Context, icono: Icono, color: Color32, px: u32) -> Option<TextureHandle> {
    let fuente = fuente_con_color(icono, color);
    let opciones = resvg::usvg::Options::default();
    let resolvers = resvg::usvg::Resolvers::default();
    let arbol = resvg::usvg::Tree::from_str(&fuente, &opciones, &resolvers).ok()?;
    let mut mapa = resvg::tiny_skia::Pixmap::new(px, px)?;
    let escala = px as f32 / arbol.size().width().max(1.0);
    resvg::render(
        &arbol,
        resvg::tiny_skia::Transform::from_scale(escala, escala),
        &mut mapa.as_mut(),
    );
    let imagen = ColorImage::from_rgba_premultiplied([px as usize, px as usize], mapa.data());
    Some(ctx.load_texture(
        format!(
            "icono-{}-{}-{:02X}{:02X}{:02X}",
            icono.nombre(),
            px,
            color.r(),
            color.g(),
            color.b()
        ),
        imagen,
        TextureOptions::LINEAR,
    ))
}

/// Icono de una herramienta de edicion.
pub fn herramienta(
    iconos: &mut Iconos,
    ctx: &Context,
    painter: &Painter,
    rect: Rect,
    herramienta: Herramienta,
    color: Color32,
) {
    let icono = match herramienta {
        Herramienta::Seleccionar => Icono::Mano,
        Herramienta::EditarTexto => Icono::Cursor,
        Herramienta::Texto => Icono::Texto,
        Herramienta::Imagen => Icono::Imagen,
        Herramienta::Firma => Icono::Pluma,
    };
    iconos.dibujar(ctx, painter, rect, icono, color);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_los_iconos_svg_se_convierten_y_dibujan() {
        let color = Color32::from_rgb(0xB2, 0x3A, 0x2B);
        let todos = [
            Icono::Luna,
            Icono::Sol,
            Icono::Mano,
            Icono::Pluma,
            Icono::Cursor,
            Icono::Texto,
            Icono::Imagen,
            Icono::Descargar,
            Icono::Quitar,
            Icono::Engranaje,
        ];
        for icono in todos {
            let fuente = fuente_con_color(icono, color);
            assert!(
                fuente.contains("<path fill=\"#B23A2B\""),
                "{icono:?}: el SVG no tiene una ruta a la que aplicar el color"
            );
            let opciones = resvg::usvg::Options::default();
            let resolvers = resvg::usvg::Resolvers::default();
            let arbol = resvg::usvg::Tree::from_str(&fuente, &opciones, &resolvers)
                .unwrap_or_else(|e| panic!("{icono:?}: SVG no valido: {e}"));
            let mut mapa = resvg::tiny_skia::Pixmap::new(32, 32).expect("mapa de pixeles");
            let escala = 32.0 / arbol.size().width().max(1.0);
            resvg::render(
                &arbol,
                resvg::tiny_skia::Transform::from_scale(escala, escala),
                &mut mapa.as_mut(),
            );
            assert!(
                mapa.data().as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0),
                "{icono:?}: el SVG no dibuja ningun pixel"
            );
        }
    }

    #[test]
    fn la_mascota_de_erapage_se_convierte() {
        let opciones = resvg::usvg::Options::default();
        let resolvers = resvg::usvg::Resolvers::default();
        let arbol = resvg::usvg::Tree::from_str(
            include_str!("../assets/erapage-logo.svg"),
            &opciones,
            &resolvers,
        )
        .expect("mascota SVG valida");
        let mut mapa = resvg::tiny_skia::Pixmap::new(64, 64).expect("mapa de pixeles");
        let escala = 64.0 / arbol.size().width().max(1.0);
        resvg::render(
            &arbol,
            resvg::tiny_skia::Transform::from_scale(escala, escala),
            &mut mapa.as_mut(),
        );
        assert!(
            mapa.data().as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0),
            "la mascota no dibuja ningun pixel"
        );
    }
}
