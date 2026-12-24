//! Error propio: su texto está en español y se puede mostrar tal cual.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Mensaje(String),
    Cancelado,
}

/// Resultado habitual del núcleo.
pub type Resultado<T> = std::result::Result<T, Error>;

impl Error {
    pub fn nuevo(mensaje: impl Into<String>) -> Self {
        Error::Mensaje(mensaje.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Mensaje(m) => f.write_str(m),
            Error::Cancelado => f.write_str("Se canceló."),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind as K;
        Error::nuevo(match e.kind() {
            K::NotFound => "No se encontró el archivo o la carpeta.".to_string(),
            K::PermissionDenied => {
                "No hay permiso para leer o escribir ese archivo. Puede que otro programa lo esté usando.".to_string()
            }
            K::StorageFull => "El disco está lleno. Libera espacio e inténtalo de nuevo.".to_string(),
            _ => format!("Falló una operación con archivos (detalle: {e})."),
        })
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::nuevo(format!("Hay datos con un formato que no se entiende (detalle: {e})."))
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // Sin la dirección: puede llevar firmas temporales.
        let e = e.without_url();
        Error::nuevo(format!("No se pudo conectar. Revisa tu internet (detalle: {e})."))
    }
}
