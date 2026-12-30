//! Idioma de la interfaz: español (por defecto) e inglés.
//! El idioma se guarda en los ajustes y se consulta desde cualquier modulo.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Idioma {
    #[default]
    Espanol,
    Ingles,
}

impl Idioma {
    pub const TODOS: [Idioma; 2] = [Idioma::Espanol, Idioma::Ingles];

    /// Nombre del idioma escrito en ese mismo idioma.
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Espanol => "Español",
            Self::Ingles => "English",
        }
    }

    /// Clave que se guarda en el archivo de ajustes.
    pub fn clave(self) -> &'static str {
        match self {
            Self::Espanol => "es",
            Self::Ingles => "en",
        }
    }

    pub fn de_clave(texto: &str) -> Option<Self> {
        match texto {
            "es" => Some(Self::Espanol),
            "en" => Some(Self::Ingles),
            _ => None,
        }
    }
}

static ACTUAL: AtomicU8 = AtomicU8::new(0);

/// Idioma que usa la interfaz en este momento.
pub fn actual() -> Idioma {
    if ACTUAL.load(Ordering::Relaxed) == 1 {
        Idioma::Ingles
    } else {
        Idioma::Espanol
    }
}

/// Cambia el idioma de la interfaz.
pub fn fijar(idioma: Idioma) {
    ACTUAL.store(
        match idioma {
            Idioma::Espanol => 0,
            Idioma::Ingles => 1,
        },
        Ordering::Relaxed,
    );
}

/// Texto en el idioma actual: `es` en español, `en` en inglés.
pub fn t(es: &'static str, en: &'static str) -> &'static str {
    match actual() {
        Idioma::Espanol => es,
        Idioma::Ingles => en,
    }
}

/// Texto sin argumentos en el idioma actual.
#[macro_export]
macro_rules! tr {
    ($es:literal, $en:literal $(,)?) => {
        $crate::idioma::t($es, $en)
    };
}

/// Texto con formato en el idioma actual.
#[macro_export]
macro_rules! trf {
    ($es:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $crate::idioma::actual() {
            $crate::idioma::Idioma::Espanol => format!($es $(, $arg)*),
            $crate::idioma::Idioma::Ingles => format!($en $(, $arg)*),
        }
    };
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_claves_van_y_vuelven() {
        assert_eq!(Idioma::de_clave("es"), Some(Idioma::Espanol));
        assert_eq!(Idioma::de_clave("en"), Some(Idioma::Ingles));
        assert_eq!(Idioma::de_clave("fr"), None);
        assert_eq!(Idioma::Espanol.clave(), "es");
        assert_eq!(Idioma::Ingles.clave(), "en");
        assert_eq!(Idioma::Espanol.nombre(), "Español");
        assert_eq!(Idioma::Ingles.nombre(), "English");
    }

    #[test]
    fn el_idioma_actual_se_cambia() {
        fijar(Idioma::Espanol);
        assert_eq!(actual(), Idioma::Espanol);
        assert_eq!(t("Hola", "Hello"), "Hola");
        fijar(Idioma::Ingles);
        assert_eq!(actual(), Idioma::Ingles);
        assert_eq!(t("Hola", "Hello"), "Hello");
        assert_eq!(trf!("{} páginas", "{} pages", 3), "3 pages");
        fijar(Idioma::Espanol);
        assert_eq!(trf!("{} páginas", "{} pages", 3), "3 páginas");
    }
}
