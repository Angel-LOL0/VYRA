use crate::audit::audit;
use crate::db::SETTING_KEYS;
use crate::{Pos, Result, SettingsMap};
use rusqlite::{params, Connection, OptionalExtension};

pub(crate) fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn validate_setting(key: &str, value: &str) -> Result<()> {
    if !SETTING_KEYS.contains(&key) {
        return Err(format!("Ajuste desconocido: {key}").into());
    }
    if key == "default_tax" || key == "cashier_max_discount_pct" {
        let n: f64 = value
            .trim()
            .parse()
            .map_err(|_| format!("El ajuste «{key}» debe ser un número"))?;
        if !(0.0..=100.0).contains(&n) {
            return Err(format!("El ajuste «{key}» debe estar entre 0 y 100").into());
        }
    }
    if key == "printer_name" && value.chars().count() > 200 {
        return Err("El nombre de la impresora es demasiado largo".into());
    }
    Ok(())
}

impl Pos {
    pub fn get_settings(&self) -> Result<SettingsMap> {
        self.user()?;
        let conn = self.conn()?;
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().collect())
    }

    pub fn save_settings(&self, values: SettingsMap) -> Result<()> {
        let admin = self.admin()?;
        for (k, v) in &values {
            validate_setting(k, v)?;
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        for (k, v) in &values {
            tx.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) \
                ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v.trim()],
            )?;
        }
        audit(
            &tx,
            Some(&admin),
            "settings.save",
            &format!("{} ajustes", values.len()),
        )?;
        tx.commit()?;
        Ok(())
    }
}
