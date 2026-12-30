//! Actualizaciones automaticas con cargo-packager-updater.
//! La app consulta un manifiesto `latest.json` publicado en el servidor,
//! comprueba la firma con la clave publica y, si hay una version nueva,
//! descarga e instala el instalador NSIS.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use cargo_packager_updater::{
    Config, Update, UpdaterBuilder, WindowsConfig, WindowsUpdateInstallMode, semver::Version,
    url::Url,
};

use crate::trf;

/// Version de la app que se esta ejecutando.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Cuenta de GitHub que publica las versiones.
pub const PROPIETARIO: &str = "editpdf-dev";
/// Nombre del repositorio de GitHub que publica las versiones.
pub const REPOSITORIO: &str = "EraPage";

/// Clave publica de firma (contenido de `updater.key.pub`).
/// La clave privada correspondiente no se guarda en el proyecto.
pub const CLAVE_PUBLICA: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEQ3Qjc1OEEzOTdDM0UyNzMKUldSejRzT1hvMWkzMTlWeTFVbkgwUldHWUJ0R1FmVGN4LzdwZzBlYTlScXBEYWRiVjB5M1JhMk0K";

/// Tiempo maximo de espera al consultar el servidor, en segundos.
const ESPERA_SEGUNDOS: u64 = 20;

/// Direccion del manifiesto de la ultima version publicada.
pub fn endpoint() -> String {
    format!("https://github.com/{PROPIETARIO}/{REPOSITORIO}/releases/latest/download/latest.json")
}

/// Indica si ya se indico la cuenta y el repositorio donde se publica.
pub fn servidor_configurado() -> bool {
    !PROPIETARIO.is_empty() && PROPIETARIO != "USUARIO" && !REPOSITORIO.is_empty()
}

/// Version nueva encontrada, lista para descargar e instalar.
pub struct Actualizacion {
    pub version: String,
    pub notas: Option<String>,
    update: Update,
}

/// Estado del boton «Buscar actualizaciones» en Ajustes.
#[derive(Default)]
pub enum EstadoActualizacion {
    #[default]
    Inactivo,
    Buscando(Receiver<Result<Option<Actualizacion>, String>>),
    AlDia,
    Disponible(Box<Actualizacion>),
    Instalando(Receiver<Result<(), String>>),
    Error(String),
}

fn configuracion() -> Result<Config, String> {
    if !servidor_configurado() {
        return Err(trf!(
            "Aún no hay un servidor de actualizaciones configurado.",
            "No update server is configured yet."
        ));
    }
    let url = Url::parse(&endpoint()).map_err(|e| {
        trf!(
            "La direccion del servidor no es valida: {e}",
            "The server address is not valid: {e}"
        )
    })?;
    Ok(Config {
        endpoints: vec![url],
        pubkey: CLAVE_PUBLICA.to_owned(),
        windows: Some(WindowsConfig {
            installer_args: None,
            install_mode: Some(WindowsUpdateInstallMode::Passive),
        }),
    })
}

fn comprobar() -> Result<Option<Actualizacion>, String> {
    let config = configuracion()?;
    let actual = Version::parse(VERSION).map_err(|e| {
        trf!(
            "La version instalada no es valida: {e}",
            "The installed version is not valid: {e}"
        )
    })?;
    let updater = UpdaterBuilder::new(actual, config)
        .timeout(Duration::from_secs(ESPERA_SEGUNDOS))
        .build()
        .map_err(|e| {
            trf!(
                "No se pudo preparar la busqueda de actualizaciones: {e}",
                "Could not prepare the update check: {e}"
            )
        })?;
    match updater.check() {
        Ok(Some(update)) => Ok(Some(Actualizacion {
            version: update.version.clone(),
            notas: update.body.clone(),
            update,
        })),
        Ok(None) => Ok(None),
        Err(e) => Err(trf!(
            "No se pudo comprobar si hay actualizaciones: {e}",
            "Could not check for updates: {e}"
        )),
    }
}

/// Lanza la busqueda de actualizaciones en segundo plano.
/// El resultado llega por el canal del estado «Buscando».
pub fn iniciar_busqueda() -> EstadoActualizacion {
    if !servidor_configurado() {
        return EstadoActualizacion::Error(trf!(
            "Aún no hay un servidor de actualizaciones configurado.",
            "No update server is configured yet."
        ));
    }
    let (envio, recibo) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = envio.send(comprobar());
    });
    EstadoActualizacion::Buscando(recibo)
}

/// Descarga e instala la actualizacion en segundo plano.
/// Si funciona, el instalador cierra la app y la vuelve a abrir.
pub fn iniciar_instalacion(actualizacion: Box<Actualizacion>) -> EstadoActualizacion {
    let (envio, recibo) = mpsc::channel();
    std::thread::spawn(move || {
        let resultado = actualizacion
            .update
            .download_and_install()
            .map_err(|e| {
                trf!(
                    "No se pudo instalar la actualizacion: {e}",
                    "Could not install the update: {e}"
                )
            });
        let _ = envio.send(resultado);
    });
    EstadoActualizacion::Instalando(recibo)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_version_instalada_es_valida() {
        assert!(Version::parse(VERSION).is_ok());
    }

    #[test]
    fn una_version_mayor_es_una_actualizacion() {
        let actual = Version::parse(VERSION).unwrap();
        let nueva = Version::parse("99.0.0").unwrap();
        assert!(nueva > actual);
        let vieja = Version::parse("0.0.1").unwrap();
        if actual > vieja {
            assert!(vieja < actual);
        }
    }

    #[test]
    fn el_endpoint_es_https_y_apunta_al_manifiesto() {
        let url = endpoint();
        assert!(url.starts_with("https://"));
        assert!(url.ends_with("/latest.json"));
        assert!(Url::parse(&url).is_ok());
    }

    #[test]
    fn la_clave_publica_parece_base64() {
        assert!(CLAVE_PUBLICA.len() > 60);
        assert_eq!(CLAVE_PUBLICA.len() % 4, 0);
        assert!(
            CLAVE_PUBLICA
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=')
        );
    }

    #[test]
    fn el_estado_inicial_esta_inactivo() {
        assert!(matches!(
            EstadoActualizacion::default(),
            EstadoActualizacion::Inactivo
        ));
    }
}
