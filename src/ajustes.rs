//! Ajustes de la app: tamano de interfaz, animaciones, tema e idioma.
//! Se guardan en %APPDATA%\EditPDF\ajustes.txt, con una opcion por linea.

use std::path::{Path, PathBuf};

use crate::idioma::Idioma;
use crate::tema::Tema;
use crate::{tr, trf};

const NOMBRE_ARCHIVO: &str = "ajustes.txt";

/// Tamano general de la interfaz (textos, iconos y controles).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TamanoInterfaz {
    Compacto,
    #[default]
    Normal,
    Grande,
}

impl TamanoInterfaz {
    pub const TODOS: [Self; 3] = [Self::Compacto, Self::Normal, Self::Grande];

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Compacto => tr!("Compacto", "Compact"),
            Self::Normal => tr!("Normal", "Normal"),
            Self::Grande => tr!("Grande", "Large"),
        }
    }

    fn clave(self) -> &'static str {
        match self {
            Self::Compacto => "compacto",
            Self::Normal => "normal",
            Self::Grande => "grande",
        }
    }

    fn de_clave(texto: &str) -> Option<Self> {
        match texto {
            "compacto" => Some(Self::Compacto),
            "normal" => Some(Self::Normal),
            "grande" => Some(Self::Grande),
            _ => None,
        }
    }

    /// Factor de escala que se aplica a toda la interfaz.
    pub fn escala(self) -> f32 {
        match self {
            Self::Compacto => 0.88,
            Self::Normal => 1.0,
            Self::Grande => 1.18,
        }
    }
}

/// Preferencias del usuario. Los valores por defecto son los originales.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ajustes {
    pub tamano: TamanoInterfaz,
    pub animaciones: bool,
    pub tema: Tema,
    pub idioma: Idioma,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            tamano: TamanoInterfaz::Normal,
            animaciones: true,
            tema: Tema::Claro,
            idioma: Idioma::Espanol,
        }
    }
}

/// Carpeta donde la app guarda sus datos (%APPDATA%\EditPDF).
pub fn carpeta_datos() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))?;
    Some(base.join("EditPDF"))
}

/// Archivo donde se guardan los ajustes.
pub fn archivo_ajustes() -> Option<PathBuf> {
    Some(carpeta_datos()?.join(NOMBRE_ARCHIVO))
}

/// Lee los ajustes de un archivo. Lo que falte o no se entienda usa el valor por defecto.
pub fn leer_de(archivo: &Path) -> Ajustes {
    let mut ajustes = Ajustes::default();
    let Ok(texto) = std::fs::read_to_string(archivo) else {
        return ajustes;
    };
    for linea in texto.lines() {
        let Some((clave, valor)) = linea.split_once('=') else {
            continue;
        };
        let valor = valor.trim();
        match clave.trim() {
            "tamano" => {
                if let Some(t) = TamanoInterfaz::de_clave(valor) {
                    ajustes.tamano = t;
                }
            }
            "animaciones" => match valor {
                "si" => ajustes.animaciones = true,
                "no" => ajustes.animaciones = false,
                _ => {}
            },
            "tema" => {
                if let Some(t) = Tema::de_clave(valor) {
                    ajustes.tema = t;
                }
            }
            "idioma" => {
                if let Some(i) = Idioma::de_clave(valor) {
                    ajustes.idioma = i;
                }
            }
            _ => {}
        }
    }
    ajustes
}

/// Escribe los ajustes en el archivo, creando la carpeta si hace falta.
pub fn escribir_en(archivo: &Path, ajustes: &Ajustes) -> Result<(), String> {
    if let Some(dir) = archivo.parent() {
        std::fs::create_dir_all(dir).map_err(|e| {
            trf!(
                "No se pudo crear la carpeta de ajustes: {e}",
                "Could not create the settings folder: {e}"
            )
        })?;
    }
    let texto = format!(
        "tamano={}\nanimaciones={}\ntema={}\nidioma={}\n",
        ajustes.tamano.clave(),
        if ajustes.animaciones { "si" } else { "no" },
        ajustes.tema.clave(),
        ajustes.idioma.clave()
    );
    std::fs::write(archivo, texto).map_err(|e| {
        trf!(
            "No se pudo guardar los ajustes: {e}",
            "Could not save the settings: {e}"
        )
    })
}

/// Ajustes guardados de la app.
pub fn cargar() -> Ajustes {
    archivo_ajustes()
        .map(|archivo| leer_de(&archivo))
        .unwrap_or_default()
}

/// Guarda los ajustes de la app. Si falla, solo no se recuerdan.
pub fn guardar(ajustes: &Ajustes) {
    if let Some(archivo) = archivo_ajustes() {
        let _ = escribir_en(&archivo, ajustes);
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
            "editpdf-ajustes-{}-{nombre}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn valores_por_defecto_si_no_existe_el_archivo() {
        let dir = temporal("sin-archivo");
        let leidos = leer_de(&dir.join("no-existe.txt"));
        assert_eq!(leidos, Ajustes::default());
        assert_eq!(leidos.tamano, TamanoInterfaz::Normal);
        assert!(leidos.animaciones);
        assert_eq!(leidos.tema, Tema::Claro);
        assert_eq!(leidos.idioma, Idioma::Espanol);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn guardar_y_leer_conservan_los_ajustes() {
        let dir = temporal("ida-vuelta");
        let archivo = dir.join("sub").join("ajustes.txt");
        let ajustes = Ajustes {
            tamano: TamanoInterfaz::Grande,
            animaciones: false,
            tema: Tema::Oscuro,
            idioma: Idioma::Ingles,
        };
        escribir_en(&archivo, &ajustes).unwrap();
        assert_eq!(leer_de(&archivo), ajustes);
        let compacto = Ajustes {
            tamano: TamanoInterfaz::Compacto,
            animaciones: true,
            tema: Tema::Claro,
            idioma: Idioma::Espanol,
        };
        escribir_en(&archivo, &compacto).unwrap();
        assert_eq!(leer_de(&archivo), compacto);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lineas_raras_o_invalidas_se_ignoran() {
        let dir = temporal("invalidas");
        let archivo = dir.join("ajustes.txt");
        std::fs::write(
            &archivo,
            "tamano=enorme\nanimaciones=quizas\ntema=rosa\notra_cosa=1\nsin_igual\n",
        )
        .unwrap();
        assert_eq!(leer_de(&archivo), Ajustes::default());
        std::fs::write(
            &archivo,
            "tamano=compacto\nanimaciones=no\ntema=oscuro\nidioma=en\n",
        )
        .unwrap();
        let leidos = leer_de(&archivo);
        assert_eq!(leidos.tamano, TamanoInterfaz::Compacto);
        assert!(!leidos.animaciones);
        assert_eq!(leidos.tema, Tema::Oscuro);
        assert_eq!(leidos.idioma, Idioma::Ingles);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn las_escalas_crecen_con_el_tamano() {
        assert!(TamanoInterfaz::Compacto.escala() < 1.0);
        assert_eq!(TamanoInterfaz::Normal.escala(), 1.0);
        assert!(TamanoInterfaz::Grande.escala() > 1.0);
    }
}
