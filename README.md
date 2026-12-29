# EraPage

![EraPage](assets/erapage-banner.png)

**Edición y gestión de PDF.** Editor de PDF de escritorio para Windows, escrito en Rust con egui.
Todo el procesamiento ocurre en tu equipo: la app no usa servicios externos.

[![Descargar EraPage 1.1.0](https://img.shields.io/badge/Descargar-EraPage%201.1.0-6228AE?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/editpdf-dev/EraPage/releases/latest)
[![Releases](https://img.shields.io/badge/Releases-v1.1.0-3B2A5A?style=for-the-badge&logo=github&logoColor=white)](https://github.com/editpdf-dev/EraPage/releases)
[![Licencia MIT](https://img.shields.io/badge/Licencia-MIT-2EA44F?style=for-the-badge&logo=opensourceinitiative&logoColor=white)](LICENSE)

---

## 🇪🇸 Español

### ✨ Descripción

EraPage es un editor de PDF que funciona sin conexión. Abre un archivo de tu equipo, arrástralo a la ventana o elígelo en la pantalla de inicio; verás cada página tal como se imprime, con zoom y miniaturas.

**Así funciona:**

1. 📂 **Abre un PDF.** Usa «Abrir PDF…», la pantalla de inicio o arrastra el archivo a la ventana. También puedes abrirlo desde el explorador pasando la ruta como argumento.
2. 🔍 **Revisa la página.** Muévete con la rueda, el zoom o las miniaturas, y busca palabras con Ctrl+F.
3. ✏️ **Edita.** Con las herramientas de edición escribe texto nuevo, reescribe líneas del PDF original, coloca imágenes PNG o JPG, dibuja y coloca tu firma, y mueve, cambia de tamaño o elimina elementos. Deshacer y rehacer (Ctrl+Z, Ctrl+Y) te acompañan en todo momento.
4. 📑 **Organiza las páginas.** Reordena, gira, elimina o une páginas de otro PDF.
5. 🔄 **Convierte y comprime.** Pasa imágenes a PDF, exporta páginas como imágenes o reduce el tamaño de un PDF.
6. 💾 **Guarda.** Guarda sobre el mismo archivo (Ctrl+S) o crea una copia nueva (Ctrl+Mayús+S). Los cambios se escriben en un PDF; la app avisa si hay cambios sin guardar antes de cerrar.

🔒 Todo el proceso ocurre en tu equipo: los documentos no se suben a ningún servidor ni salen de tu PC. La única conexión a internet es opcional y solo se usa para buscar actualizaciones o abrir el enlace de Ko-fi.

### ⬇️ Instalación

EraPage funciona en Windows de 64 bits (Windows 10 u 11). No hace falta instalar Rust ni otros programas.

1. **Descarga el instalador.** Pulsa el botón «Descargar EraPage 1.1.0» de arriba o abre la [página de versiones](https://github.com/editpdf-dev/EraPage/releases/latest) y, en «Assets», pulsa `editpdf_1.1.0_x64-setup.exe`.
2. **Abre el archivo descargado.** Está en tu carpeta «Descargas». Haz doble clic en `editpdf_1.1.0_x64-setup.exe`.
3. **Si Windows muestra un aviso de seguridad** («Windows ha protegido tu PC»), pulsa «Más información» y después «Ejecutar de todas formas». El instalador no tiene un certificado de pago; por eso puede salir ese aviso.
4. **Sigue el asistente.** Pulsa «Siguiente» en la bienvenida, elige la carpeta de instalación (o deja la que propone), elige la carpeta del menú Inicio y pulsa «Instalar». No pide permisos de administrador: se instala solo para tu usuario.
5. **Termina.** Marca «Crear acceso directo en el escritorio» si quieres un acceso directo. Pulsa «Finalizar»; si dejas marcada la casilla para abrir la app, EraPage se inicia en ese momento.
6. **Abre EraPage cuando quieras** desde el acceso directo del escritorio, el menú Inicio o la búsqueda de Windows.

> ⚠️ **Aviso de Windows Defender.** Algunos equipos muestran «Amenaza encontrada» (por ejemplo `Trojan:Win32/Wacatac.C!ml`) al abrir el instalador. Es un falso positivo: el instalador no está firmado y Defender lo marca por error; la app no contiene malware. Para instalar, abre **Seguridad de Windows → Protección contra virus y amenazas → Historial de protección**, abre la alerta, pulsa **Acciones → Permitir en el dispositivo** y vuelve a abrir el instalador. Si ya está en cuarentena, pulsa primero **Restaurar**.

### 🔁 Actualizar

Puedes actualizar EraPage desde la propia app, sin descargar ni instalar nada a mano. La app busca la versión nueva en GitHub, la descarga, la instala y se vuelve a abrir.

1. **Guarda tu trabajo.** Si tienes un PDF abierto con cambios sin guardar, guárdalo antes (Ctrl+S). La app no instala una actualización si hay cambios pendientes.
2. **Abre Ajustes.** Pulsa el engranaje de arriba a la derecha o Ctrl+,.
3. **Pulsa «Buscar actualizaciones»** en la sección «Actualizaciones». Debajo verás la versión que tienes instalada.
   - Si dice «Ya tienes la última versión.», no hay nada más que hacer.
   - Si dice «Hay una versión nueva: X», con sus notas, pulsa «Descargar e instalar».
4. **Espera.** Aparece «Descargando e instalando la actualización…». La app se cierra, el instalador aplica la versión nueva y EraPage se abre de nuevo ya actualizada.

Necesitas conexión a internet para buscar e instalar la actualización. Si prefieres hacerlo a mano, descarga el instalador de la última versión y ábrelo como en la instalación: el instalador reemplaza la versión anterior.

### 🗑️ Desinstalar

Abre Configuración → Aplicaciones → Aplicaciones instaladas, busca «EraPage» y pulsa «Desinstalar». También puedes ejecutar `uninstall.exe` desde la carpeta de instalación. Tus PDF no se tocan; los ajustes y la lista de recientes quedan en `%APPDATA%\EditPDF`.

### ⚖️ Licencia

EraPage es software libre con licencia **MIT** (el texto completo está en el archivo [LICENSE](LICENSE)). Puedes:

- ✅ usar el programa para lo que quieras, también con fines comerciales;
- ✅ copiarlo y compartirlo;
- ✅ modificarlo y publicar tu propia versión.

La única condición es que conserves el aviso de derechos de autor y el texto de la licencia en las copias y versiones que compartas. El programa se entrega «tal cual», sin garantías: el autor no responde de los daños que pueda causar su uso.

---

## 🇺🇸 English

### ✨ Description

EraPage is a PDF editor that works offline. Open a file from your computer, drag it onto the window or pick it on the start screen. You will see each page as it prints, with zoom and thumbnails.

**How it works:**

1. 📂 **Open a PDF.** Use «Abrir PDF…», the start screen, or drag the file onto the window. You can also open it from Explorer by passing the path as an argument.
2. 🔍 **Read the page.** Move around with the wheel, zoom or thumbnails, and search for words with Ctrl+F.
3. ✏️ **Edit.** With the editing tools, add new text, rewrite lines of the original PDF, place PNG or JPG images, draw and place your signature, and move, resize or delete items. Undo and redo (Ctrl+Z, Ctrl+Y) work at any time.
4. 📑 **Organize pages.** Reorder, rotate, delete or merge pages from another PDF.
5. 🔄 **Convert and compress.** Turn images into a PDF, export pages as images, or make a PDF smaller.
6. 💾 **Save.** Save over the same file (Ctrl+S) or make a new copy (Ctrl+Shift+S). Changes are written to a PDF; the app warns you about unsaved changes before closing.

🔒 Everything runs on your computer: your documents are never uploaded to a server or leave your PC. The only internet connection is optional and is used only to check for updates or open the Ko-fi link.

### ⬇️ Installation

EraPage runs on 64-bit Windows (Windows 10 or 11). You do not need Rust or any other program.

1. **Download the installer.** Click «Descargar EraPage 1.1.0» above or open the [releases page](https://github.com/editpdf-dev/EraPage/releases/latest) and, under «Assets», click `editpdf_1.1.0_x64-setup.exe`.
2. **Open the downloaded file** in your Downloads folder (double-click it).
3. **If Windows shows a security warning**, click «Más información» and then «Ejecutar de todas formas». The installer has no paid certificate, so this warning may appear.
4. **Follow the wizard:** Next, install folder, Start menu folder, Install. It installs for the current user only and does not ask for administrator rights.
5. **Finish.** Tick «Crear acceso directo en el escritorio» for a desktop shortcut, then click Finish. Leave the run checkbox ticked to open EraPage right away.
6. **Open EraPage later** from the desktop shortcut or the Start menu.

> ⚠️ **Windows Defender warning.** Some PCs show **Threat found** (for example `Trojan:Win32/Wacatac.C!ml`) when you open the installer. This is a false positive: the installer is not code-signed and Defender flags it by mistake; the app contains no malware. To install, open **Windows Security → Virus & threat protection → Protection history**, open the alert, click **Actions → Allow on device** and open the installer again. If it is already quarantined, click **Restore** first.

### 🔁 Updating

You can update EraPage from inside the app; you do not need to download or install anything by hand. The app looks for a new version on GitHub, downloads it, installs it and opens again.

1. **Save your work.** If you have an open PDF with unsaved changes, save it first (Ctrl+S). The app will not install an update while there are pending changes.
2. **Open Settings.** Click the gear at the top right or press Ctrl+,.
3. **Click «Buscar actualizaciones»** in the «Actualizaciones» section. Under it you will see the version you have installed.
   - If it says «Ya tienes la última versión.», you are up to date.
   - If it says «Hay una versión nueva: X», with its notes, click «Descargar e instalar».
4. **Wait.** It shows «Descargando e instalando la actualización…». The app closes, the installer applies the new version and EraPage opens again, already updated.

You need an internet connection to find and install the update. To do it by hand, download the installer of the latest version and run it as in the installation: the installer replaces the previous version.

### 🗑️ Uninstalling

Open Windows Settings → Apps → Installed apps, find EraPage and click Uninstall. You can also run `uninstall.exe` from the install folder. Your PDF files are not touched; settings and recent files stay in `%APPDATA%\EditPDF`.

### ⚖️ License

EraPage is free software under the **MIT** license (the full text is in the [LICENSE](LICENSE) file). You can:

- ✅ use the program for anything, including commercial use;
- ✅ copy and share it;
- ✅ modify it and publish your own version.

The only condition is that you keep the copyright notice and the license text in the copies and versions you share. The software is provided «as is», without warranty of any kind: the author is not liable for any damage caused by its use.
