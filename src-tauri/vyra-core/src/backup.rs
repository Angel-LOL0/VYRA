use crate::audit::audit;
use crate::db::{self, REQUIRED_TABLES};
use crate::{BackupFile, Error, Pos, Result, SCHEMA_VERSION};
use rusqlite::backup::Backup;
use rusqlite::{params, Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::Duration;

const KEEP_AUTO_BACKUPS: usize = 14;

/// Comprueba que un archivo es una base de datos íntegra y compatible con esta versión.
pub(crate) fn check_db_file(path: &Path) -> Result<()> {
    if !path.is_file() {
        return Err("El archivo de respaldo no existe".into());
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| Error::Msg("El archivo no es una base de datos válida".into()))?;
    let ic: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|_| Error::Msg("El archivo no es una base de datos válida".into()))?;
    if ic != "ok" {
        return Err(format!("El respaldo está dañado: {ic}").into());
    }
    for t in REQUIRED_TABLES {
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name = ?1",
            params![t],
            |r| r.get(0),
        )?;
        if n == 0 {
            return Err(format!("El archivo no parece un respaldo de VYRA (falta la tabla «{t}»)").into());
        }
    }
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v > SCHEMA_VERSION {
        return Err("El respaldo pertenece a una versión más nueva de la aplicación".into());
    }
    Ok(())
}

/// Archivo temporal de trabajo que se borra siempre (también si hay error o pánico).
struct StagedFile(PathBuf);

impl StagedFile {
    fn new(src: &Path) -> StagedFile {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let name = format!("pos-restore-{}-{n}.db", std::process::id());
        let dir = src.parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
        // Mismo disco que el respaldo; si no se puede escribir allí, la carpeta temporal.
        let p = dir.join(&name);
        let ok = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).is_ok();
        StagedFile(if ok { p } else { std::env::temp_dir().join(name) })
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        for ext in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{ext}", self.0.display()));
        }
    }
}

fn timestamp(conn: &Connection) -> Result<String> {
    Ok(conn.query_row("SELECT strftime('%Y%m%d-%H%M%S','now','localtime')", [], |r| r.get(0))?)
}

impl Pos {
    /// Copia consistente de la base de datos a `dest` (un solo archivo, sin -wal/-shm) y la verifica.
    pub(crate) fn backup_to(&self, dest: &Path) -> Result<()> {
        if dest.exists() {
            std::fs::remove_file(dest)?;
        }
        if let Some(parent) = dest.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let path_str = dest
            .to_str()
            .ok_or_else(|| Error::Msg("Ruta de respaldo no válida".into()))?
            .to_string();
        {
            let conn = self.conn()?;
            conn.execute("VACUUM INTO ?1", params![path_str])?;
        }
        if let Err(e) = check_db_file(dest) {
            let _ = std::fs::remove_file(dest);
            return Err(e);
        }
        Ok(())
    }

    /// Crea un respaldo en la ruta indicada (solo administradores).
    pub fn create_backup(&self, dest: &Path) -> Result<()> {
        let admin = self.admin()?;
        self.backup_to(dest)?;
        let conn = self.conn()?;
        audit(&conn, Some(&admin), "backup.create", &dest.display().to_string())?;
        Ok(())
    }

    /// Respaldo automático en la carpeta de respaldos (conserva los últimos 14).
    pub fn auto_backup(&self) -> Result<PathBuf> {
        let dir = self
            .backup_dir
            .clone()
            .ok_or_else(|| Error::Msg("No hay carpeta de respaldos configurada".into()))?;
        let stamp = {
            let conn = self.conn()?;
            timestamp(&conn)?
        };
        let dest = dir.join(format!("pos-auto-{stamp}.db"));
        self.backup_to(&dest)?;
        self.rotate_auto_backups(&dir);
        Ok(dest)
    }

    fn rotate_auto_backups(&self, dir: &Path) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut files: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("pos-auto-") && n.ends_with(".db"))
                    .unwrap_or(false)
            })
            .collect();
        files.sort();
        while files.len() > KEEP_AUTO_BACKUPS {
            let _ = std::fs::remove_file(files.remove(0));
        }
    }

    pub fn list_backups(&self) -> Result<Vec<BackupFile>> {
        self.admin()?;
        let Some(dir) = &self.backup_dir else { return Ok(vec![]) };
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir)?.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("db") {
                continue;
            }
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(BackupFile {
                name: p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string(),
                path: p.display().to_string(),
                size,
            });
        }
        out.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(out)
    }

    /// Restaura un respaldo sobre esta instalación.
    ///
    /// * Se valida el archivo ANTES de tocar nada (íntegro, tablas, versión).
    /// * Se guarda una copia de seguridad de los datos actuales.
    /// * Reemplaza TODO (usuarios, productos, ventas…): hay que iniciar sesión de nuevo.
    /// * En una instalación nueva (sin usuarios) no hace falta iniciar sesión; en una que ya
    ///   tiene usuarios solo lo puede hacer un administrador.
    pub fn restore_backup(&self, src: &Path) -> Result<()> {
        let fresh = self.needs_setup()?;
        let actor = if fresh { None } else { Some(self.admin()?) };
        check_db_file(src)?;

        if !fresh {
            if let Some(dir) = &self.backup_dir {
                let stamp = {
                    let conn = self.conn()?;
                    timestamp(&conn)?
                };
                self.backup_to(&dir.join(format!("pos-prerestore-{stamp}.db")))?;
            }
        }

        // 1) Se prepara una copia de trabajo (temporal) del respaldo: ahí se migra y se verifica.
        //    Si algo falla, la base actual NO se ha tocado.
        let staged = StagedFile::new(src);
        {
            let src_conn = Connection::open_with_flags(src, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let mut tmp = Connection::open(&staged.0)?;
            {
                let backup = Backup::new(&src_conn, &mut tmp)?;
                backup.run_to_completion(256, Duration::from_millis(0), None)?;
            }
            db::apply_pragmas(&tmp)?;
            db::migrate(&tmp, None).map_err(|e| Error::Msg(format!("No se pudo restaurar el respaldo: {e}")))?;
            let ic: String = tmp.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
            if ic != "ok" {
                return Err(format!("El respaldo quedó dañado al prepararlo: {ic}").into());
            }
        }
        // 2) Volcado atómico (la API de respaldo de SQLite revierte si se interrumpe).
        let staged_conn = Connection::open_with_flags(&staged.0, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        {
            let mut conn = self.conn()?;
            {
                let backup = Backup::new(&staged_conn, &mut conn)?;
                backup.run_to_completion(256, Duration::from_millis(0), None)?;
            }
            db::apply_pragmas(&conn)?;
            audit(
                &conn,
                None,
                "backup.restore",
                &format!("{} (por {})", src.display(), actor.map(|u| u.username).unwrap_or_else(|| "instalación nueva".into())),
            )?;
        }
        // Los usuarios cambiaron: la sesión actual ya no es válida.
        self.set_session(None);
        Ok(())
    }
}
