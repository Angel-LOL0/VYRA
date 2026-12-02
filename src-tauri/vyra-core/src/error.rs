use serde::{Serialize, Serializer};

#[derive(Debug)]
pub enum Error {
    /// Error de validación o de regla de negocio.
    Msg(String),
    /// El usuario autenticado no tiene permiso para la operación.
    Forbidden(String),
    /// No hay sesión iniciada.
    Unauthenticated,
}

pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Msg(m) | Error::Forbidden(m) => write!(f, "{m}"),
            Error::Unauthenticated => write!(f, "Inicia sesión para continuar"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        let text = e.to_string();
        if text.contains("UNIQUE constraint failed") {
            Error::Msg(
                "Ya existe un registro con ese valor (SKU, código de barras, usuario o nombre)."
                    .into(),
            )
        } else {
            Error::Msg(format!("Error de base de datos: {text}"))
        }
    }
}

impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Error::Msg(s.to_string())
    }
}

impl From<String> for Error {
    fn from(s: String) -> Self {
        Error::Msg(s)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Msg(format!("Archivo no válido: {e}"))
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Msg(format!("Error de archivo: {e}"))
    }
}

pub fn forbidden<T>(msg: &str) -> Result<T> {
    Err(Error::Forbidden(msg.to_string()))
}

// Se envía al frontend como texto.
impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
