//! Notas de parches: cambios breves de cada version, de la mas nueva a la mas vieja.

use crate::idioma::{self, Idioma};

pub struct NotasVersion {
    pub version: &'static str,
    pub cambios: &'static [&'static str],
    pub cambios_en: &'static [&'static str],
}

impl NotasVersion {
    /// Cambios de esta version en el idioma actual.
    pub fn cambios(&self) -> &'static [&'static str] {
        match idioma::actual() {
            Idioma::Espanol => self.cambios,
            Idioma::Ingles => self.cambios_en,
        }
    }
}

pub const NOTAS: &[NotasVersion] = &[
    NotasVersion {
        version: "1.4.2",
        cambios: &[
            "Arreglo de errores.",
        ],
        cambios_en: &[
            "Bug fixes.",
        ],
    },
    NotasVersion {
        version: "1.4.1",
        cambios: &[
            "Icono nuevo de EraPage en el ejecutable y en el instalador. El acceso directo, el archivo .exe y «Aplicaciones instaladas» ya muestran el icono del programa.",
        ],
        cambios_en: &[
            "New EraPage icon in the executable and the installer. The shortcut, the .exe file and «Installed apps» now show the program icon.",
        ],
    },
    NotasVersion {
        version: "1.4.0",
        cambios: &[
            "Selector de idioma en Ajustes: español e inglés. Toda la interfaz y las notas de parches se traducen.",
            "Un solo botón de tema (claro u oscuro) en la barra superior.",
            "Pestañas más compactas y barra inferior con el nombre del archivo.",
            "Iconos nuevos en las herramientas: Seleccionar (mano), Editar texto (cursor), Texto y Firma (pluma).",
            "Asas circulares en las esquinas para cambiar el tamaño de las imágenes. Mantén Shift (o desmarca «Mantener proporción») para estirar el ancho y el alto por separado.",
            "Botón de guardar con icono de descarga al final de la barra de herramientas; se resalta cuando hay cambios sin guardar.",
        ],
        cambios_en: &[
            "Language selector in Settings: Spanish and English. The whole interface and the release notes are translated.",
            "A single theme button (light or dark) in the top bar.",
            "More compact tabs and a bottom bar with the file name.",
            "New tool icons: Select (hand), Edit text (cursor), Text and Signature (pen).",
            "Round handles on the corners to resize images. Hold Shift (or clear «Keep proportions») to stretch width and height separately.",
            "Save button with a download icon at the end of the tool bar; it is highlighted when there are unsaved changes.",
        ],
    },
    NotasVersion {
        version: "1.3.0",
        cambios: &[
            "Botón «Guardar» siempre visible en la barra superior; se resalta cuando hay cambios sin guardar.",
            "Varios PDF abiertos a la vez en pestañas, dentro de la misma ventana. Ctrl+O o «+» abre otra pestaña.",
            "Botón «Menú» para volver al inicio sin cerrar el documento. Si hay un documento editado de fondo, la app avisa antes de abrir otro y deja guardarlo, no guardarlo o cancelar.",
            "Fuentes del dispositivo: el selector incluye las fuentes instaladas en Windows y puedes añadir tus propios archivos .ttf. La fuente se incrusta en el PDF al guardar.",
            "Nueva ventana «Notas de parches» en Ayuda.",
        ],
        cambios_en: &[
            "«Save» button always visible in the top bar; it is highlighted when there are unsaved changes.",
            "Several PDFs open at the same time in tabs, inside the same window. Ctrl+O or «+» opens another tab.",
            "«Menu» button to go back to the start without closing the document. If there is an edited document in the background, the app warns before opening another one and lets you save it, not save it or cancel.",
            "Device fonts: the selector includes the fonts installed in Windows and you can add your own .ttf files. The font is embedded in the PDF when saving.",
            "New «Release notes» window in Help.",
        ],
    },
    NotasVersion {
        version: "1.2.0",
        cambios: &[
            "La app recuerda si la ventana estaba maximizada, su tamaño y su posición entre sesiones.",
        ],
        cambios_en: &[
            "The app remembers whether the window was maximized, its size and its position between sessions.",
        ],
    },
    NotasVersion {
        version: "1.1.0",
        cambios: &[
            "Cambio de nombre a EraPage, logo e icono nuevos, descripción en español e inglés.",
            "Instalador personalizado con el banner y la mascota.",
        ],
        cambios_en: &[
            "Renamed to EraPage, new logo and icon, description in Spanish and English.",
            "Custom installer with the banner and the mascot.",
        ],
    },
];
