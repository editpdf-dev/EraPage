//! Notas de parches: cambios breves de cada version, de la mas nueva a la mas vieja.

pub struct NotasVersion {
    pub version: &'static str,
    pub cambios: &'static [&'static str],
}

pub const NOTAS: &[NotasVersion] = &[
    NotasVersion {
        version: "1.3.0",
        cambios: &[
            "Botón «Guardar» siempre visible en la barra superior; se resalta cuando hay cambios sin guardar.",
            "Varios PDF abiertos a la vez en pestañas, dentro de la misma ventana. Ctrl+O o «+» abre otra pestaña.",
            "Botón «Menú» para volver al inicio sin cerrar el documento. Si hay un documento editado de fondo, la app avisa antes de abrir otro y deja guardarlo, no guardarlo o cancelar.",
            "Fuentes del dispositivo: el selector incluye las fuentes instaladas en Windows y puedes añadir tus propios archivos .ttf. La fuente se incrusta en el PDF al guardar.",
            "Nueva ventana «Notas de parches» en Ayuda.",
        ],
    },
    NotasVersion {
        version: "1.2.0",
        cambios: &[
            "La app recuerda si la ventana estaba maximizada, su tamaño y su posición entre sesiones.",
        ],
    },
    NotasVersion {
        version: "1.1.0",
        cambios: &[
            "Cambio de nombre a EraPage, logo e icono nuevos, descripción en español e inglés.",
            "Instalador personalizado con el banner y la mascota.",
        ],
    },
];
