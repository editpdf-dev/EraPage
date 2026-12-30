//! Fuentes del dispositivo: detecta las fuentes instaladas en Windows y las
//! fuentes .ttf que el usuario anade. Los archivos se leen del disco (local).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use crate::trf;

/// Largo maximo del nombre visible de una fuente.
const MAX_NOMBRE: usize = 60;

struct Entrada {
    nombre: String,
    ruta: Option<PathBuf>,
    datos: OnceLock<Result<Arc<Vec<u8>>, String>>,
}

static REGISTRO: OnceLock<Mutex<Vec<Arc<Entrada>>>> = OnceLock::new();

fn registro() -> &'static Mutex<Vec<Arc<Entrada>>> {
    REGISTRO.get_or_init(|| Mutex::new(Vec::new()))
}

fn bloqueo<T>(resultado: Result<T, std::sync::PoisonError<T>>) -> T {
    match resultado {
        Ok(guardia) => guardia,
        Err(error) => error.into_inner(),
    }
}

/// Lista de fuentes disponibles: (indice, nombre visible).
pub fn entradas() -> Vec<(u32, String)> {
    let lista = bloqueo(registro().lock());
    lista
        .iter()
        .enumerate()
        .map(|(i, e)| (i as u32, e.nombre.clone()))
        .collect()
}

/// Nombre visible de una fuente del dispositivo.
pub fn nombre(indice: u32) -> String {
    let lista = bloqueo(registro().lock());
    lista
        .get(indice as usize)
        .map(|e| e.nombre.clone())
        .unwrap_or_else(|| trf!("Fuente del dispositivo", "Device font"))
}

/// Bytes del archivo de la fuente, leidos una sola vez.
pub fn datos(indice: u32) -> Result<Arc<Vec<u8>>, String> {
    let entrada = {
        let lista = bloqueo(registro().lock());
        lista.get(indice as usize).cloned()
    };
    let Some(entrada) = entrada else {
        return Err(trf!("La fuente ya no está disponible.", "The font is no longer available."));
    };
    let resultado = entrada.datos.get_or_init(|| match &entrada.ruta {
        Some(ruta) => std::fs::read(ruta)
            .map(Arc::new)
            .map_err(|e| trf!("No se pudo leer la fuente «{}»: {e}", "Could not read the font “{}”: {e}", entrada.nombre)),
        None => Err(trf!("La fuente no tiene archivo.", "The font has no file.")),
    });
    resultado.clone()
}

/// Archivo donde se anotan las fuentes anadidas por el usuario.
fn archivo_usuario() -> Option<PathBuf> {
    Some(crate::ajustes::carpeta_datos()?.join("fuentes.txt"))
}

fn rutas_usuario() -> Vec<PathBuf> {
    let Some(archivo) = archivo_usuario() else {
        return Vec::new();
    };
    let Ok(texto) = std::fs::read_to_string(archivo) else {
        return Vec::new();
    };
    texto
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect()
}

fn anotar_usuario(ruta: &Path) {
    let Some(archivo) = archivo_usuario() else {
        return;
    };
    let mut rutas = rutas_usuario();
    if rutas.iter().any(|r| misma_ruta(r, ruta)) {
        return;
    }
    rutas.push(ruta.to_path_buf());
    if let Some(dir) = archivo.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let texto = rutas
        .iter()
        .map(|r| r.display().to_string())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let _ = std::fs::write(archivo, texto);
}

fn misma_ruta(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

fn ya_registrada(ruta: &Path) -> Option<u32> {
    let lista = bloqueo(registro().lock());
    lista
        .iter()
        .position(|e| e.ruta.as_deref().is_some_and(|r| misma_ruta(r, ruta)))
        .map(|i| i as u32)
}

/// Lee el nombre de la fuente si el archivo es una fuente TrueType valida.
fn nombre_de(datos: &[u8]) -> Option<String> {
    let cara = ttf_parser::Face::parse(datos, 0).ok()?;
    cara.tables().glyf?;
    let familia = nombre_id(&cara, 16)
        .or_else(|| nombre_id(&cara, 1))
        .unwrap_or_else(|| trf!("Fuente", "Font"));
    let estilo = nombre_id(&cara, 17)
        .or_else(|| nombre_id(&cara, 2))
        .unwrap_or_default();
    let estilo = estilo.trim();
    let nombre = if estilo.is_empty()
        || estilo.eq_ignore_ascii_case("Regular")
        || estilo.eq_ignore_ascii_case("Normal")
    {
        familia
    } else {
        format!("{familia} {estilo}")
    };
    Some(nombre.chars().take(MAX_NOMBRE).collect())
}

fn nombre_id(cara: &ttf_parser::Face<'_>, id: u16) -> Option<String> {
    let mut mejor: Option<(u8, String)> = None;
    for nombre in cara.names() {
        if nombre.name_id != id {
            continue;
        }
        let Some(texto) = nombre.to_string() else {
            continue;
        };
        let texto = texto.trim().to_owned();
        if texto.is_empty() {
            continue;
        }
        let prioridad = if nombre.platform_id == ttf_parser::PlatformId::Windows {
            0
        } else {
            1
        };
        if mejor.as_ref().is_none_or(|(p, _)| prioridad < *p) {
            mejor = Some((prioridad, texto));
        }
    }
    mejor.map(|(_, texto)| texto)
}

/// Carpetas de Windows donde se instalan las fuentes.
fn carpetas_sistema() -> Vec<PathBuf> {
    let mut carpetas = Vec::new();
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    carpetas.push(windir.join("Fonts"));
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        carpetas.push(
            PathBuf::from(local)
                .join("Microsoft")
                .join("Windows")
                .join("Fonts"),
        );
    }
    carpetas
}

/// Registra una fuente a partir de su archivo y la recuerda para la proxima vez.
pub fn agregar(ruta: &Path) -> Result<u32, String> {
    if let Some(indice) = ya_registrada(ruta) {
        return Ok(indice);
    }
    let datos = std::fs::read(ruta)
        .map_err(|e| trf!("No se pudo leer el archivo de la fuente: {e}", "Could not read the font file: {e}"))?;
    let Some(nombre) = nombre_de(&datos) else {
        return Err(
            "No se pudo leer la fuente. Usa un archivo .ttf (TrueType) de un solo tipo de letra."
                .to_owned(),
        );
    };
    let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
    let entrada = Arc::new(Entrada {
        nombre,
        ruta: Some(ruta.clone()),
        datos: OnceLock::new(),
    });
    let _ = entrada.datos.set(Ok(Arc::new(datos)));
    let indice = {
        let mut lista = bloqueo(registro().lock());
        lista.push(entrada);
        (lista.len() - 1) as u32
    };
    anotar_usuario(&ruta);
    Ok(indice)
}

/// Registra una fuente en memoria para las pruebas (sin archivo ni disco).
#[cfg(test)]
pub fn de_prueba(nombre: &str, datos: Vec<u8>) -> u32 {
    let entrada = Arc::new(Entrada {
        nombre: nombre.to_owned(),
        ruta: None,
        datos: OnceLock::new(),
    });
    let _ = entrada.datos.set(Ok(Arc::new(datos)));
    let mut lista = bloqueo(registro().lock());
    lista.push(entrada);
    (lista.len() - 1) as u32
}

/// Busca fuentes nuevas: las instaladas en Windows y las anadidas por el usuario.
/// Devuelve cuantas fuentes nuevas se anadieron.
pub fn sincronizar() -> Result<usize, String> {
    let mut candidatos: Vec<PathBuf> = Vec::new();
    for carpeta in carpetas_sistema() {
        let Ok(lectura) = std::fs::read_dir(&carpeta) else {
            continue;
        };
        for archivo in lectura.flatten() {
            let ruta = archivo.path();
            let extension = ruta.extension().and_then(|e| e.to_str()).unwrap_or_default();
            if extension.eq_ignore_ascii_case("ttf") {
                candidatos.push(ruta);
            }
        }
    }
    candidatos.extend(rutas_usuario());
    candidatos.sort();

    let mut nuevas: Vec<(PathBuf, String)> = Vec::new();
    for ruta in candidatos {
        if ya_registrada(&ruta).is_some()
            || nuevas.iter().any(|(r, _)| misma_ruta(r, &ruta))
        {
            continue;
        }
        let Ok(datos) = std::fs::read(&ruta) else {
            continue;
        };
        let Some(nombre) = nombre_de(&datos) else {
            continue;
        };
        nuevas.push((ruta, nombre));
    }

    let mut lista = bloqueo(registro().lock());
    let mut total = 0;
    for (ruta, nombre) in nuevas {
        if lista
            .iter()
            .any(|e| e.ruta.as_deref().is_some_and(|r| misma_ruta(r, &ruta)))
        {
            continue;
        }
        lista.push(Arc::new(Entrada {
            nombre,
            ruta: Some(ruta),
            datos: OnceLock::new(),
        }));
        total += 1;
    }
    Ok(total)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_el_nombre_de_una_fuente_ttf() {
        let datos = include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf");
        let nombre = nombre_de(datos).expect("nombre");
        assert!(nombre.contains("IBM Plex Sans"), "nombre: {nombre}");
    }

    #[test]
    fn rechaza_un_archivo_que_no_es_fuente() {
        assert!(nombre_de(b"esto no es una fuente").is_none());
    }
}
