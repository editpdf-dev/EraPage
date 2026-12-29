//! Estado de la ventana: si estaba maximizada, su tamano y su posicion.
//! Se guarda en %APPDATA%\EditPDF\ventana.txt, con una opcion por linea.

use std::path::{Path, PathBuf};

use crate::ajustes::carpeta_datos;

const NOMBRE_ARCHIVO: &str = "ventana.txt";

/// Tamano minimo permitido para la ventana (en puntos independientes de la pantalla).
pub const ANCHO_MIN: f32 = 900.0;
pub const ALTO_MIN: f32 = 600.0;

/// Tamano y posicion de la ventana normal, y si estaba maximizada.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ventana {
    pub maximizada: bool,
    pub ancho: f32,
    pub alto: f32,
    /// Esquina superior izquierda del marco. `None` deja que Windows la coloque.
    pub posicion: Option<(f32, f32)>,
}

impl Default for Ventana {
    fn default() -> Self {
        Self {
            maximizada: false,
            ancho: 1180.0,
            alto: 760.0,
            posicion: None,
        }
    }
}

/// Archivo donde se guarda el estado de la ventana.
pub fn archivo_ventana() -> Option<PathBuf> {
    Some(carpeta_datos()?.join(NOMBRE_ARCHIVO))
}

/// Lee el estado de la ventana de un archivo. Lo que falte o no se entienda usa el valor por defecto.
pub fn leer_de(archivo: &Path) -> Ventana {
    let mut ventana = Ventana::default();
    let Ok(texto) = std::fs::read_to_string(archivo) else {
        return ventana;
    };
    let mut x = None;
    let mut y = None;
    for linea in texto.lines() {
        let Some((clave, valor)) = linea.split_once('=') else {
            continue;
        };
        let valor = valor.trim();
        match clave.trim() {
            "maximizada" => match valor {
                "si" => ventana.maximizada = true,
                "no" => ventana.maximizada = false,
                _ => {}
            },
            "ancho" => {
                if let Ok(v) = valor.parse::<f32>()
                    && v.is_finite()
                {
                    ventana.ancho = v.max(ANCHO_MIN);
                }
            }
            "alto" => {
                if let Ok(v) = valor.parse::<f32>()
                    && v.is_finite()
                {
                    ventana.alto = v.max(ALTO_MIN);
                }
            }
            "x" => x = valor.parse::<f32>().ok().filter(|v| v.is_finite()),
            "y" => y = valor.parse::<f32>().ok().filter(|v| v.is_finite()),
            _ => {}
        }
    }
    if let (Some(x), Some(y)) = (x, y) {
        ventana.posicion = Some((x, y));
    }
    ventana
}

/// Escribe el estado de la ventana en el archivo, creando la carpeta si hace falta.
pub fn escribir_en(archivo: &Path, ventana: &Ventana) -> Result<(), String> {
    if let Some(dir) = archivo.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("No se pudo crear la carpeta de ajustes: {e}"))?;
    }
    let mut texto = format!(
        "maximizada={}\nancho={:.0}\nalto={:.0}\n",
        if ventana.maximizada { "si" } else { "no" },
        ventana.ancho,
        ventana.alto
    );
    if let Some((x, y)) = ventana.posicion {
        texto.push_str(&format!("x={x:.0}\ny={y:.0}\n"));
    }
    std::fs::write(archivo, texto)
        .map_err(|e| format!("No se pudo guardar el estado de la ventana: {e}"))
}

/// Estado de la ventana guardado. Si no hay archivo, usa los valores originales.
pub fn cargar() -> Ventana {
    archivo_ventana()
        .map(|archivo| leer_de(&archivo))
        .unwrap_or_default()
}

/// Guarda el estado de la ventana. Si falla, solo no se recuerda.
pub fn guardar(ventana: &Ventana) {
    if let Some(archivo) = archivo_ventana() {
        let _ = escribir_en(&archivo, ventana);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static CONTADOR: AtomicU32 = AtomicU32::new(0);

    fn temporal(nombre: &str) -> PathBuf {
        let n = CONTADOR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "editpdf-ventana-{}-{nombre}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn valores_por_defecto_si_no_existe_el_archivo() {
        let dir = temporal("sin-archivo");
        let leida = leer_de(&dir.join("no-existe.txt"));
        assert_eq!(leida, Ventana::default());
        assert!(!leida.maximizada);
        assert_eq!((leida.ancho, leida.alto), (1180.0, 760.0));
        assert_eq!(leida.posicion, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn guardar_y_leer_conservan_el_estado() {
        let dir = temporal("ida-vuelta");
        let archivo = dir.join("sub").join("ventana.txt");
        let maximizada = Ventana {
            maximizada: true,
            ancho: 1024.0,
            alto: 700.0,
            posicion: Some((-120.0, 40.0)),
        };
        escribir_en(&archivo, &maximizada).unwrap();
        assert_eq!(leer_de(&archivo), maximizada);
        let normal = Ventana {
            maximizada: false,
            ancho: 1400.0,
            alto: 900.0,
            posicion: None,
        };
        escribir_en(&archivo, &normal).unwrap();
        assert_eq!(leer_de(&archivo), normal);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lineas_raras_o_invalidas_se_ignoran() {
        let dir = temporal("invalidas");
        let archivo = dir.join("ventana.txt");
        std::fs::write(
            &archivo,
            "maximizada=quizas\nancho=80\nalto=50\nx=hola\ny=20\notra_cosa=1\nsin_igual\n",
        )
        .unwrap();
        let leida = leer_de(&archivo);
        assert!(!leida.maximizada);
        assert_eq!((leida.ancho, leida.alto), (ANCHO_MIN, ALTO_MIN));
        assert_eq!(leida.posicion, None);
        std::fs::write(
            &archivo,
            "maximizada=si\nancho=1300\nalto=820\nx=-300\ny=15\n",
        )
        .unwrap();
        let leida = leer_de(&archivo);
        assert!(leida.maximizada);
        assert_eq!((leida.ancho, leida.alto), (1300.0, 820.0));
        assert_eq!(leida.posicion, Some((-300.0, 15.0)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
