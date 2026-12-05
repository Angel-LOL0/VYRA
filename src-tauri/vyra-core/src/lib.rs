//! Lógica de negocio de VYRA, independiente de Tauri para poder probarla en cualquier máquina.
//!
//! Todas las operaciones públicas viven en [`Pos`] y comprueban los permisos del usuario
//! con sesión iniciada. Las operaciones que tocan varias tablas se ejecutan en una sola
//! transacción de SQLite: o se guardan completas o no se guarda nada.

mod audit;
mod auth;
mod backup;
mod cash;
mod catalog;
mod customers;
mod db;
mod error;
mod inventory;
mod inventory_io;
mod models;
pub mod money;
mod printing;
mod profile;
mod reports;
mod sales;
mod settings;
mod verify;

pub use audit::{describe, Described};
pub use error::{Error, Result};
pub use models::*;
pub use sales::Fault;

use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const SCHEMA_VERSION: i64 = 2;

pub struct Pos {
    conn: Mutex<Connection>,
    session: Mutex<Option<User>>,
    backup_dir: Option<PathBuf>,
    /// Intentos fallidos de inicio de sesión por usuario (solo en memoria; ver `auth.rs`).
    pub(crate) login_guard: Mutex<LoginGuard>,
}

/// Límite de intentos fallidos: tras `max_fails` seguidos para un mismo usuario, ese usuario
/// queda bloqueado `lock` (por defecto 5 intentos → 30 s). Se reinicia al abrir el programa.
pub(crate) struct LoginGuard {
    pub max_fails: u32,
    pub lock: Duration,
    pub entries: HashMap<String, (u32, Option<Instant>)>,
}

impl Pos {
    /// Abre (o crea) la base de datos. `backup_dir` es donde se guardan los respaldos automáticos.
    pub fn open(db_path: &Path, backup_dir: Option<PathBuf>) -> Result<Pos> {
        if let Some(dir) = &backup_dir {
            std::fs::create_dir_all(dir)?;
        }
        let conn = db::open(db_path)?;
        Ok(Pos {
            conn: Mutex::new(conn),
            session: Mutex::new(None),
            backup_dir,
            login_guard: Mutex::new(LoginGuard { max_fails: 5, lock: Duration::from_secs(30), entries: HashMap::new() }),
        })
    }

    /// Versión del esquema instalada (`PRAGMA user_version`).
    pub fn schema_version(&self) -> Result<i64> {
        db::schema_version(&*self.conn()?)
    }

    /// Historial de migraciones aplicadas: (versión, nombre, fecha, notas).
    pub fn migration_history(&self) -> Result<Vec<(i64, String, String, String)>> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare("SELECT version, name, applied_at, notes FROM schema_migrations ORDER BY version")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Si un hilo entró en pánico a media operación, su transacción ya se revirtió al
    /// destruirse; es seguro seguir usando la conexión.
    pub(crate) fn conn(&self) -> Result<MutexGuard<'_, Connection>> {
        Ok(self.conn.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn set_session(&self, user: Option<User>) {
        if let Ok(mut s) = self.session.lock() {
            *s = user;
        }
    }

    /// Usuario con sesión iniciada, o `Unauthenticated`.
    ///
    /// La sesión guarda solo QUIÉN es; el rol y si sigue activo se leen de la base en CADA
    /// operación. Así, desactivar a un usuario o cambiarle el rol surte efecto de inmediato y
    /// una sesión no puede sobrevivir a un usuario que ya no existe (p. ej. tras restaurar).
    /// (Ningún llamador retiene la conexión al llamar aquí: no hay riesgo de bloqueo mutuo.)
    pub(crate) fn user(&self) -> Result<User> {
        let cached = self
            .session
            .lock()
            .map_err(|_| Error::Msg("Sesión no disponible".into()))?
            .clone()
            .ok_or(Error::Unauthenticated)?;
        let fresh = {
            let conn = self.conn()?;
            auth::load_user(&conn, cached.id)?
        };
        match fresh {
            Some(u) if u.active => {
                self.set_session(Some(u.clone()));
                Ok(u)
            }
            _ => {
                self.set_session(None);
                Err(Error::Unauthenticated)
            }
        }
    }

    /// Usuario administrador, o `Forbidden`.
    pub(crate) fn admin(&self) -> Result<User> {
        let u = self.user()?;
        if u.role == Role::Admin {
            Ok(u)
        } else {
            Err(Error::Forbidden(
                "Esta operación requiere permisos de administrador".into(),
            ))
        }
    }
}

/// Redondeo de CANTIDADES físicas (existencias). El dinero NO usa esto: ver `money`.
pub(crate) fn round_qty(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Recorta espacios y convierte cadenas vacías en None (evita choques en columnas UNIQUE).
pub(crate) fn nz(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}
