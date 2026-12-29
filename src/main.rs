#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualizacion;
mod ajustes;
mod app;
mod convertir;
mod edicion;
mod guardar;
mod iconos;
mod paginas;
mod recientes;
mod tema;
mod visor;

use eframe::egui;

fn main() -> eframe::Result {
    let icono = eframe::icon_data::from_png_bytes(include_bytes!("../icons/icon.png"))
        .expect("el icono de la app debe ser un PNG valido");

    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("EraPage")
            .with_app_id("EraPage")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 600.0])
            .with_icon(icono)
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "EraPage",
        opciones,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
