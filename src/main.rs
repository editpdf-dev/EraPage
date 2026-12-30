#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualizacion;
mod ajustes;
mod app;
mod convertir;
mod edicion;
mod fuentes;
mod guardar;
mod iconos;
mod idioma;
mod novedades;
mod paginas;
mod recientes;
mod tema;
mod ventana;
mod visor;

use eframe::egui;

fn main() -> eframe::Result {
    let icono = eframe::icon_data::from_png_bytes(include_bytes!("../icons/icon.png"))
        .expect("el icono de la app debe ser un PNG valido");

    // Recupera el estado de la ventana de la ultima vez (maximizada, tamano y posicion).
    let estado = ventana::cargar();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("EraPage")
        .with_app_id("EraPage")
        .with_inner_size([estado.ancho, estado.alto])
        .with_min_inner_size([ventana::ANCHO_MIN, ventana::ALTO_MIN])
        .with_maximized(estado.maximizada)
        .with_icon(icono)
        .with_drag_and_drop(true);
    if let Some((x, y)) = estado.posicion {
        viewport = viewport.with_position([x, y]);
    }
    let opciones = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "EraPage",
        opciones,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
