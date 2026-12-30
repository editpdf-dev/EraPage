//! Lista de PDF abiertos recientemente.
//! Se guarda en %APPDATA%\EditPDF\recientes.txt, con una ruta por linea.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Local};
use crate::trf;

/// Maximo de archivos que recuerda la lista.
pub const MAXIMO: usize = 15;
const NOMBRE_ARCHIVO: &str = "recientes.txt";

/// Datos de un archivo reciente, leidos del disco en cada consulta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reciente {
    pub ruta: PathBuf,
    pub nombre: String,
    pub tamano: u64,
    pub modificado: Option<SystemTime>,
}

/// Archivo donde se guarda la lista.
pub fn archivo_lista() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))?;
    Some(base.join("EditPDF").join(NOMBRE_ARCHIVO))
}

/// Clave para comparar rutas sin distinguir mayusculas (Windows no las distingue).
fn clave(ruta: &Path) -> String {
    ruta.to_string_lossy().to_lowercase()
}

/// Lee la lista de un archivo, sin duplicados.
pub fn leer_de(archivo: &Path) -> Vec<PathBuf> {
    let Ok(texto) = std::fs::read_to_string(archivo) else {
        return Vec::new();
    };
    let mut lista: Vec<PathBuf> = Vec::new();
    for linea in texto.lines() {
        let linea = linea.trim();
        if linea.is_empty() {
            continue;
        }
        let ruta = PathBuf::from(linea);
        if !lista.iter().any(|r| clave(r) == clave(&ruta)) {
            lista.push(ruta);
        }
        if lista.len() >= MAXIMO {
            break;
        }
    }
    lista
}

/// Escribe la lista en el archivo, creando la carpeta si hace falta.
pub fn escribir_en(archivo: &Path, lista: &[PathBuf]) -> Result<(), String> {
    if let Some(dir) = archivo.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| trf!("No se pudo crear la carpeta de recientes: {e}", "Could not create the recent list folder: {e}"))?;
    }
    let texto: String = lista
        .iter()
        .take(MAXIMO)
        .map(|r| format!("{}\n", r.display()))
        .collect();
    std::fs::write(archivo, texto)
        .map_err(|e| trf!("No se pudo guardar la lista de recientes: {e}", "Could not save the recent list: {e}"))
}

/// Lista guardada de la app.
pub fn cargar() -> Vec<PathBuf> {
    archivo_lista()
        .map(|archivo| leer_de(&archivo))
        .unwrap_or_default()
}

/// Guarda la lista de la app. Si falla, no es un error grave: solo no se recuerda.
pub fn guardar(lista: &[PathBuf]) {
    if let Some(archivo) = archivo_lista() {
        let _ = escribir_en(&archivo, lista);
    }
}

/// Pone la ruta en el primer puesto, sin duplicados y sin pasar de MAXIMO.
pub fn anadir(lista: &mut Vec<PathBuf>, ruta: &Path) {
    let k = clave(ruta);
    lista.retain(|r| clave(r) != k);
    lista.insert(0, ruta.to_path_buf());
    lista.truncate(MAXIMO);
}

/// Quita la ruta de la lista (no borra el archivo).
pub fn quitar(lista: &mut Vec<PathBuf>, ruta: &Path) {
    let k = clave(ruta);
    lista.retain(|r| clave(r) != k);
}

/// Lee del disco los datos de cada ruta. Descarta las que ya no existen.
pub fn listar(lista: &[PathBuf]) -> Vec<Reciente> {
    lista
        .iter()
        .filter_map(|ruta| {
            let meta = std::fs::metadata(ruta).ok()?;
            if !meta.is_file() {
                return None;
            }
            let nombre = ruta
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "documento.pdf".to_owned());
            Some(Reciente {
                ruta: ruta.clone(),
                nombre,
                tamano: meta.len(),
                modificado: meta.modified().ok(),
            })
        })
        .collect()
}

/// Fecha y hora local del sistema, como "27/12/2026 18:40".
pub fn fecha_local(tiempo: SystemTime) -> String {
    let fecha: DateTime<Local> = DateTime::from(tiempo);
    fecha.format("%d/%m/%Y %H:%M").to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static CONTADOR: AtomicU32 = AtomicU32::new(0);

    /// Carpeta temporal propia de cada prueba.
    fn temporal(nombre: &str) -> PathBuf {
        let n = CONTADOR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "editpdf-recientes-{}-{nombre}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn anadir_pone_primero_sin_duplicados_y_respeta_el_maximo() {
        let mut lista = vec![PathBuf::from("C:/docs/a.pdf"), PathBuf::from("C:/docs/b.pdf")];
        anadir(&mut lista, Path::new("C:/docs/B.PDF"));
        assert_eq!(
            lista,
            vec![PathBuf::from("C:/docs/B.PDF"), PathBuf::from("C:/docs/a.pdf")]
        );
        for i in 0..20 {
            anadir(&mut lista, Path::new(&format!("C:/docs/n{i}.pdf")));
        }
        assert_eq!(lista.len(), MAXIMO);
        assert_eq!(lista[0], PathBuf::from("C:/docs/n19.pdf"));
    }

    #[test]
    fn quitar_elimina_solo_la_ruta_indicada() {
        let mut lista = vec![PathBuf::from("C:/docs/a.pdf"), PathBuf::from("C:/docs/b.pdf")];
        quitar(&mut lista, Path::new("c:/docs/A.pdf"));
        assert_eq!(lista, vec![PathBuf::from("C:/docs/b.pdf")]);
    }

    #[test]
    fn guardar_y_leer_conservan_el_orden() {
        let dir = temporal("ida-vuelta");
        let archivo = dir.join("sub").join("recientes.txt");
        let lista = vec![
            PathBuf::from("C:/docs/uno.pdf"),
            PathBuf::from("C:/docs/dos con espacio.pdf"),
        ];
        escribir_en(&archivo, &lista).unwrap();
        assert_eq!(leer_de(&archivo), lista);
        assert!(leer_de(&dir.join("no-existe.txt")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn listar_lee_datos_reales_y_descarta_archivos_que_no_existen() {
        let dir = temporal("listar");
        let existe = dir.join("factura.pdf");
        std::fs::write(&existe, b"%PDF-1.4 hola").unwrap();
        let lista = vec![dir.join("falta.pdf"), existe.clone()];
        let leidos = listar(&lista);
        assert_eq!(leidos.len(), 1);
        assert_eq!(leidos[0].ruta, existe);
        assert_eq!(leidos[0].nombre, "factura.pdf");
        assert_eq!(leidos[0].tamano, 13);
        assert!(leidos[0].modificado.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fecha_local_tiene_formato_dia_mes_ano_hora() {
        let texto = fecha_local(SystemTime::now());
        assert_eq!(texto.len(), 16, "fecha inesperada: {texto}");
        assert_eq!(texto.as_bytes()[2], b'/');
        assert_eq!(texto.as_bytes()[5], b'/');
        assert_eq!(texto.as_bytes()[10], b' ');
        assert_eq!(texto.as_bytes()[13], b':');
    }
}
