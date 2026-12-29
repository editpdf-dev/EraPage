# EraPage

**Edición y gestión de PDF.** Editor de PDF de escritorio para Windows, escrito en Rust con egui.
Todo el procesamiento ocurre en tu equipo: la app no usa servicios externos.

[![Descargar EraPage 1.1.0](https://img.shields.io/badge/Descargar-EraPage%201.1.0-6228AE?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/editpdf-dev/EraPage/releases/latest)
[![Releases](https://img.shields.io/badge/Releases-v1.1.0-3B2A5A?style=for-the-badge&logo=github&logoColor=white)](https://github.com/editpdf-dev/EraPage/releases)

## Descripción

EraPage es un editor de PDF que funciona sin conexión. Abre un archivo de tu equipo, arrástralo a la ventana o elígelo en la pantalla de inicio; verás cada página tal como se imprime, con zoom y miniaturas.

Así funciona:

1. **Abre un PDF.** Usa «Abrir PDF…», la pantalla de inicio o arrastra el archivo a la ventana. También puedes abrirlo desde el explorador pasando la ruta como argumento.
2. **Revisa la página.** Muévete con la rueda, el zoom o las miniaturas, y busca palabras con Ctrl+F.
3. **Edita.** Con las herramientas de edición escribe texto nuevo, reescribe líneas del PDF original, coloca imágenes PNG o JPG, dibuja y coloca tu firma, y mueve, cambia de tamaño o elimina elementos. Deshacer y rehacer (Ctrl+Z, Ctrl+Y) te acompañan en todo momento.
4. **Organiza las páginas.** Reordena, gira, elimina o une páginas de otro PDF.
5. **Convierte y comprime.** Pasa imágenes a PDF, exporta páginas como imágenes o reduce el tamaño de un PDF.
6. **Guarda.** Guarda sobre el mismo archivo (Ctrl+S) o crea una copia nueva (Ctrl+Mayús+S). Los cambios se escriben en un PDF; la app avisa si hay cambios sin guardar antes de cerrar.

Todo el proceso ocurre en tu equipo: los documentos no se suben a ningún servidor ni salen de tu PC. La única conexión a internet es opcional y solo se usa para buscar actualizaciones o abrir el enlace de Ko-fi.

## Instalación

EraPage funciona en Windows de 64 bits (Windows 10 u 11). No hace falta instalar Rust ni otros programas.

1. **Descarga el instalador.** Pulsa el botón «Descargar EraPage 1.1.0» de arriba o abre la [página de versiones](https://github.com/editpdf-dev/EraPage/releases/latest) y, en «Assets», pulsa `editpdf_1.1.0_x64-setup.exe`.
2. **Abre el archivo descargado.** Está en tu carpeta «Descargas». Haz doble clic en `editpdf_1.1.0_x64-setup.exe`.
3. **Si Windows muestra un aviso de seguridad** («Windows ha protegido tu PC»), pulsa «Más información» y después «Ejecutar de todas formas». El instalador no tiene un certificado de pago; por eso puede salir ese aviso.
4. **Sigue el asistente.** Pulsa «Siguiente» en la bienvenida, elige la carpeta de instalación (o deja la que propone), elige la carpeta del menú Inicio y pulsa «Instalar». No pide permisos de administrador: se instala solo para tu usuario.
5. **Termina.** Marca «Crear acceso directo en el escritorio» si quieres un acceso directo. Pulsa «Finalizar»; si dejas marcada la casilla para abrir la app, EraPage se inicia en ese momento.
6. **Abre EraPage cuando quieras** desde el acceso directo del escritorio, el menú Inicio o la búsqueda de Windows.

### Actualizar

- **Desde la app:** abre Ajustes (Ctrl+,) y pulsa «Buscar actualizaciones». Si hay una versión nueva, la app la descarga, la instala y se vuelve a abrir. Guarda antes los cambios que tengas abiertos.
- **A mano:** descarga el instalador de la última versión y ábrelo como en el paso 2. El instalador detecta la versión instalada y la reemplaza.

### Desinstalar

Abre Configuración → Aplicaciones → Aplicaciones instaladas, busca «EraPage» y pulsa «Desinstalar». También puedes ejecutar `uninstall.exe` desde la carpeta de instalación. Tus PDF no se tocan; los ajustes y la lista de recientes quedan en `%APPDATA%\EditPDF`.

## Description (English)

**PDF editing and management.** A desktop PDF editor for Windows, written in Rust with egui. All processing happens on your computer: the app uses no external services.

EraPage is a PDF editor that works offline. Open a file from your computer, drag it onto the window or pick it on the start screen. You will see each page as it prints, with zoom and thumbnails.

How it works:

1. **Open a PDF.** Use «Abrir PDF…», the start screen, or drag the file onto the window. You can also open it from Explorer by passing the path as an argument.
2. **Read the page.** Move around with the wheel, zoom or thumbnails, and search for words with Ctrl+F.
3. **Edit.** With the editing tools, add new text, rewrite lines of the original PDF, place PNG or JPG images, draw and place your signature, and move, resize or delete items. Undo and redo (Ctrl+Z, Ctrl+Y) work at any time.
4. **Organize pages.** Reorder, rotate, delete or merge pages from another PDF.
5. **Convert and compress.** Turn images into a PDF, export pages as images, or make a PDF smaller.
6. **Save.** Save over the same file (Ctrl+S) or make a new copy (Ctrl+Shift+S). Changes are written to a PDF; the app warns you about unsaved changes before closing.

Everything runs on your computer: your documents are never uploaded to a server or leave your PC. The only internet connection is optional and is used only to check for updates or open the Ko-fi link.

## Installation (English)

EraPage runs on 64-bit Windows (Windows 10 or 11). You do not need Rust or any other program.

1. **Download the installer.** Click «Descargar EraPage 1.1.0» above or open the [releases page](https://github.com/editpdf-dev/EraPage/releases/latest) and, under «Assets», click `editpdf_1.1.0_x64-setup.exe`.
2. **Open the downloaded file** in your Downloads folder (double-click it).
3. **If Windows shows a security warning**, click «Más información» and then «Ejecutar de todas formas». The installer has no paid certificate, so this warning may appear.
4. **Follow the wizard:** Next, install folder, Start menu folder, Install. It installs for the current user only and does not ask for administrator rights.
5. **Finish.** Tick «Crear acceso directo en el escritorio» for a desktop shortcut, then click Finish. Leave the run checkbox ticked to open EraPage right away.
6. **Open EraPage later** from the desktop shortcut or the Start menu.

To update, open Settings (Ctrl+,) and click «Buscar actualizaciones», or download and run the latest installer. To uninstall, open Windows Settings → Apps → Installed apps, find EraPage and click Uninstall. Your PDF files are not touched; settings and recent files stay in `%APPDATA%\EditPDF`.

## Compilar desde el código

Solo hace falta para desarrollar o modificar la app; para usarla, instala el programa como se explica arriba.

```bash
cargo run --release              # inicia la app
cargo run --release -- archivo.pdf  # abre un PDF al arrancar
cargo clippy --all-targets -- -D warnings
cargo build
cargo test
cargo packager --release --formats nsis   # instalador NSIS en dist/
```

El instalador NSIS se crea con `cargo-packager` (instalar una vez con `cargo install cargo-packager --locked`).
La configuración está en `[package.metadata.packager]` de `Cargo.toml`: instala para el usuario actual (sin administrador), en español o inglés, y copia `pdfium.dll` junto al ejecutable.
El resultado queda en `dist/` (por ejemplo `editpdf_1.1.0_x64-setup.exe`: el archivo conserva el nombre interno del paquete; el nombre visible es EraPage).

## Actualizaciones

La app usa `cargo-packager-updater`. El botón «Buscar actualizaciones» de Ajustes consulta el manifiesto `latest.json` de la última versión publicada, comprueba su firma con la clave pública de `src/actualizacion.rs` y, si hay una versión nueva, descarga e instala el instalador NSIS.

Las claves de firma se generan una vez con `cargo packager signer generate`. La clave privada, la pública y su contraseña no se guardan en el proyecto (en este equipo están en `%USERPROFILE%\.editpdf\`: `updater.key`, `updater.key.pub` y `password.txt`). No compartas esos archivos. Si se pierden, hay que generar claves nuevas, cambiar `CLAVE_PUBLICA` en `src/actualizacion.rs` y publicar una versión firmada con ellas.

Las versiones se publican en GitHub Releases del repositorio público `editpdf-dev/EraPage` (`PROPIETARIO` y `REPOSITORIO` en `src/actualizacion.rs`).

La versión 1.1.0 ya está publicada en la release `v1.1.0` con el instalador `editpdf_1.1.0_x64-setup.exe`, su firma `.sig` y `latest.json`; en `dist/` quedan las copias generadas.

Para publicar una versión:

1. Sube la versión en `Cargo.toml` (por ejemplo a `1.1.1`) y confirma que la clave pública de `src/actualizacion.rs` es la actual.
2. Genera el instalador firmado: `cargo packager --release --formats nsis -k %USERPROFILE%\.editpdf\updater.key --password <contraseña>`. Junto al instalador aparece `editpdf_<version>_x64-setup.exe.sig`.
3. Crea `latest.json` con la versión, las notas, la URL del instalador y la firma (el contenido de `.sig` pasado a base64):

```json
{
  "version": "1.1.1",
  "notes": "Cambios de la versión.",
  "pub_date": "2026-12-29T12:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "url": "https://github.com/editpdf-dev/EraPage/releases/download/v1.1.1/editpdf_1.1.1_x64-setup.exe",
      "signature": "<base64 del archivo .sig>",
      "format": "nsis"
    }
  }
}
```

4. Publica en GitHub Releases (o en tu servidor HTTPS) el instalador, su firma y `latest.json` como archivos de la versión `v1.1.1`. La URL del paso 3 debe poder descargarse sin iniciar sesión.
5. Si usas otro repositorio o servidor, cambia `PROPIETARIO` y `REPOSITORIO` (o `endpoint()`) en `src/actualizacion.rs` y genera la app de nuevo.

## Estructura

- `src/main.rs`: arranque de la ventana.
- `src/app.rs`: estado y pantallas de la app.
- `src/tema.rs`: colores morados, tipografías, tema claro/oscuro y tiempo de animación.
- `src/ajustes.rs`: ajustes de la app (tamaño de interfaz, animaciones y tema; se guardan en `%APPDATA%\EditPDF\ajustes.txt`).
- `src/actualizacion.rs`: actualizaciones automáticas (clave pública, dirección del servidor y botón «Buscar actualizaciones»).
- `src/visor.rs`: visor con PDFium (renderizado, zoom, navegación y miniaturas).
- `src/edicion.rs`: elementos editables (texto, imagen, tapa, firma), herramientas e historial.
- `src/guardar.rs`: escritura del PDF editado con lopdf.
- `src/paginas.rs`: organizar páginas (reordenar, girar, eliminar y unir PDF).
- `src/convertir.rs`: imágenes a PDF, PDF a imágenes y comprimir PDF.
- `src/recientes.rs`: lista de PDF recientes de la pantalla de inicio (se guarda en `%APPDATA%\EditPDF\recientes.txt`).
- `assets/pdfium/`: pdfium.dll precompilado de pdfium-binaries (ver `LICENSE.txt`).
- `assets/iconos-svg/`: iconos SVG de la interfaz (Font Awesome Free; ver `LICENSE.txt`). El icono de PDF ya no se usa en la interfaz.
- `assets/erapage-logo.svg`: mascota de EraPage (pantalla de inicio y ventana «Acerca de»).
- `assets/fonts/`: IBM Plex Sans y Plex Mono para la interfaz (licencia OFL, ver `OFL.txt`) y Liberation Sans, Serif y Mono para la vista previa del texto editado (mismas métricas que Helvetica, Times y Courier; ver `Liberation-LICENSE.txt`).
- `icons/`: icono de la app y del instalador (generado desde `EraPageLogoIcon.png`): `icon.ico`, `icon.png`, `128x128.png`, `128x128@2x.png`, `64x64.png` y `32x32.png`.

La carpeta de datos sigue siendo `%APPDATA%\EditPDF` (y el identificador `com.editpdf.app`) para conservar los ajustes y recientes de versiones anteriores; el nombre de la app y del instalador es EraPage.
