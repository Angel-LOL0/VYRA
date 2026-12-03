use crate::audit::audit;
use crate::error::forbidden;
use crate::{Error, Pos, Result, Role, User, UserInput};
use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rusqlite::{params, OptionalExtension, Row};

const MIN_PASSWORD: usize = 8;

fn hash_password(pw: &str) -> Result<String> {
    if pw.chars().count() < MIN_PASSWORD {
        return Err(format!("La contraseña debe tener al menos {MIN_PASSWORD} caracteres").into());
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| Error::Msg(format!("No se pudo proteger la contraseña: {e}")))
}

fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

fn map_user(r: &Row) -> rusqlite::Result<User> {
    Ok(User {
        id: r.get(0)?,
        username: r.get(1)?,
        display_name: r.get(2)?,
        role: Role::parse(&r.get::<_, String>(3)?),
        active: r.get(4)?,
    })
}

const USER_SELECT: &str = "SELECT id, username, display_name, role, active FROM users";

/// Lee un usuario por id (estado actual en la base de datos).
pub(crate) fn load_user(conn: &rusqlite::Connection, id: i64) -> Result<Option<User>> {
    Ok(conn.query_row(&format!("{USER_SELECT} WHERE id = ?1"), params![id], map_user).optional()?)
}

impl Pos {
    /// true si todavía no existe ningún usuario (primer arranque).
    pub fn needs_setup(&self) -> Result<bool> {
        let conn = self.conn()?;
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
        Ok(n == 0)
    }

    /// Crea el primer administrador e inicia sesión. Solo funciona si no hay usuarios.
    pub fn setup_first_admin(&self, username: &str, display_name: &str, password: &str) -> Result<User> {
        let username = username.trim();
        if username.is_empty() {
            return Err("El usuario es obligatorio".into());
        }
        let hash = hash_password(password)?;
        let user = {
            let mut conn = self.conn()?;
            let tx = conn.transaction()?;
            let n: i64 = tx.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
            if n > 0 {
                return forbidden("La configuración inicial ya se realizó");
            }
            let display = if display_name.trim().is_empty() { username } else { display_name.trim() };
            tx.execute(
                "INSERT INTO users (username, display_name, password_hash, role, active) VALUES (?1, ?2, ?3, 'admin', 1)",
                params![username, display, hash],
            )?;
            let id = tx.last_insert_rowid();
            let user = tx.query_row(&format!("{USER_SELECT} WHERE id = ?1"), params![id], map_user)?;
            audit(&tx, Some(&user), "setup", "Primer administrador creado")?;
            tx.commit()?;
            user
        };
        self.set_session(Some(user.clone()));
        Ok(user)
    }

    /// Cambia la política de bloqueo por intentos fallidos (para pruebas o ajustes).
    pub fn set_login_lockout(&self, max_fails: u32, lock: std::time::Duration) {
        let mut g = self.login_guard.lock().unwrap_or_else(|e| e.into_inner());
        g.max_fails = max_fails.max(1);
        g.lock = lock;
        g.entries.clear();
    }

    pub fn login(&self, username: &str, password: &str) -> Result<User> {
        let key = username.trim().to_lowercase();
        // 1) ¿Está bloqueado? Se comprueba ANTES de mirar la contraseña: ni la correcta entra.
        {
            let mut g = self.login_guard.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((_, Some(until))) = g.entries.get(&key).copied() {
                let now = std::time::Instant::now();
                if until > now {
                    let secs = (until - now).as_secs() + 1;
                    return Err(Error::Msg(format!(
                        "Demasiados intentos fallidos. Espera {secs} s e inténtalo de nuevo."
                    )));
                }
                g.entries.remove(&key); // el bloqueo ya venció
            }
        }
        let conn = self.conn()?;
        let row: Option<(User, String)> = conn
            .query_row(
                "SELECT id, username, display_name, role, active, password_hash FROM users WHERE username = ?1",
                params![username.trim()],
                |r| Ok((map_user(r)?, r.get::<_, String>(5)?)),
            )
            .optional()?;
        let bad = || Error::Msg("Usuario o contraseña incorrectos".into());
        let ok = match &row {
            Some((_, hash)) => verify_password(password, hash),
            None => false,
        };
        if !ok {
            audit(&conn, None, "login.failed", username.trim())?;
            let locked = {
                let mut g = self.login_guard.lock().unwrap_or_else(|e| e.into_inner());
                let (max, lock) = (g.max_fails, g.lock);
                let e = g.entries.entry(key).or_insert((0, None));
                e.0 += 1;
                if e.0 >= max {
                    e.0 = 0;
                    e.1 = Some(std::time::Instant::now() + lock);
                    Some(lock.as_secs().max(1))
                } else {
                    None
                }
            };
            if let Some(secs) = locked {
                audit(&conn, None, "login.lockout", username.trim())?;
                return Err(Error::Msg(format!(
                    "Demasiados intentos fallidos. Espera {secs} s e inténtalo de nuevo."
                )));
            }
            return Err(bad());
        }
        let (user, _) = row.expect("ok implica fila");
        if !user.active {
            return Err("Este usuario está desactivado".into());
        }
        self.login_guard.lock().unwrap_or_else(|e| e.into_inner()).entries.remove(&key);
        audit(&conn, Some(&user), "login", "")?;
        drop(conn);
        self.set_session(Some(user.clone()));
        Ok(user)
    }

    pub fn logout(&self) -> Result<()> {
        if let Ok(user) = self.user() {
            let conn = self.conn()?;
            audit(&conn, Some(&user), "logout", "")?;
        }
        self.set_session(None);
        Ok(())
    }

    pub fn current_user(&self) -> Option<User> {
        self.user().ok()
    }

    pub fn list_users(&self) -> Result<Vec<User>> {
        self.admin()?;
        let conn = self.conn()?;
        let mut stmt = conn.prepare(&format!("{USER_SELECT} ORDER BY username COLLATE NOCASE"))?;
        let rows = stmt.query_map([], map_user)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn save_user(&self, input: UserInput) -> Result<i64> {
        let admin = self.admin()?;
        let username = input.username.trim().to_string();
        let display = input.display_name.trim().to_string();
        if username.is_empty() || display.is_empty() {
            return Err("Usuario y nombre son obligatorios".into());
        }
        let new_hash = match input.password.as_deref().map(str::trim) {
            Some(p) if !p.is_empty() => Some(hash_password(p)?),
            _ => None,
        };

        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let id = match input.id {
            Some(id) => {
                let current: Option<(String, bool)> = tx
                    .query_row("SELECT role, active FROM users WHERE id = ?1", params![id], |r| {
                        Ok((r.get(0)?, r.get(1)?))
                    })
                    .optional()?;
                let (role, active) = current.ok_or("Usuario no encontrado")?;
                let was_active_admin = role == "admin" && active;
                let stays_active_admin = input.role == Role::Admin && input.active;
                if was_active_admin && !stays_active_admin {
                    let others: i64 = tx.query_row(
                        "SELECT COUNT(*) FROM users WHERE role='admin' AND active=1 AND id <> ?1",
                        params![id],
                        |r| r.get(0),
                    )?;
                    if others == 0 {
                        return Err("Debe quedar al menos un administrador activo".into());
                    }
                }
                tx.execute(
                    "UPDATE users SET username=?1, display_name=?2, role=?3, active=?4 WHERE id=?5",
                    params![username, display, input.role.as_str(), input.active, id],
                )?;
                if let Some(h) = &new_hash {
                    tx.execute("UPDATE users SET password_hash=?1 WHERE id=?2", params![h, id])?;
                }
                id
            }
            None => {
                let hash = new_hash.ok_or("La contraseña es obligatoria para un usuario nuevo")?;
                tx.execute(
                    "INSERT INTO users (username, display_name, password_hash, role, active) VALUES (?1,?2,?3,?4,?5)",
                    params![username, display, hash, input.role.as_str(), input.active],
                )?;
                tx.last_insert_rowid()
            }
        };
        audit(&tx, Some(&admin), "user.save", &format!("{username} ({})", input.role.as_str()))?;
        let refreshed = tx.query_row(&format!("{USER_SELECT} WHERE id = ?1"), params![id], map_user)?;
        tx.commit()?;
        drop(conn);

        // Si el administrador editó su propia cuenta, refresca la sesión.
        if admin.id == id {
            self.set_session(if refreshed.active { Some(refreshed) } else { None });
        }
        Ok(id)
    }

    pub fn change_password(&self, old: &str, new: &str) -> Result<()> {
        let user = self.user()?;
        let new_hash = hash_password(new)?;
        let conn = self.conn()?;
        let hash: String = conn.query_row(
            "SELECT password_hash FROM users WHERE id = ?1",
            params![user.id],
            |r| r.get(0),
        )?;
        if !verify_password(old, &hash) {
            return Err("La contraseña actual no es correcta".into());
        }
        conn.execute(
            "UPDATE users SET password_hash = ?1 WHERE id = ?2",
            params![new_hash, user.id],
        )?;
        audit(&conn, Some(&user), "password.change", "")?;
        Ok(())
    }

    /// Restablece la contraseña de un administrador activo desde la pantalla de acceso.
    ///
    /// Es la puerta de recuperación cuando el dueño olvidó su contraseña. No pide la
    /// anterior: en un equipo local, quien tiene acceso físico ya puede copiar o borrar
    /// `pos.db`. Para que no se use por descuido exige la frase de confirmación, no
    /// inicia sesión (hay que entrar con la contraseña nueva) y deja rastro en la bitácora.
    /// Se rechaza si hay una sesión abierta, para que no sea un atajo dentro de la app.
    pub fn reset_admin_password(&self, username: &str, new_password: &str, confirm: &str) -> Result<()> {
        const CONFIRM: &str = "RESTABLECER";
        if confirm.trim().to_uppercase() != CONFIRM {
            return Err("Escribe RESTABLECER para confirmar".into());
        }
        if self.user().is_ok() {
            return Err("Cierra la sesión antes de restablecer una contraseña".into());
        }
        let username = username.trim();
        let new_hash = hash_password(new_password)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let target: Option<(i64, String, bool)> = tx
            .query_row(
                "SELECT id, role, active FROM users WHERE username = ?1",
                params![username],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (id, role, active) = target.ok_or("No existe un administrador con ese usuario")?;
        if role != "admin" || !active {
            return Err("Ese usuario no es un administrador activo".into());
        }
        tx.execute("UPDATE users SET password_hash = ?1 WHERE id = ?2", params![new_hash, id])?;
        audit(&tx, None, "admin.reset", username)?;
        tx.commit()?;
        // Un bloqueo por intentos fallidos deja de tener sentido: la contraseña es otra.
        self.login_guard
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entries
            .remove(&username.to_lowercase());
        Ok(())
    }
}
