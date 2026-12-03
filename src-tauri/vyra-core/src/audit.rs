use crate::{AuditEntry, Pos, Result, User};
use rusqlite::{params, Connection};

pub(crate) fn audit(conn: &Connection, user: Option<&User>, action: &str, detail: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO audit_log (user_id, username, action, detail) VALUES (?1, ?2, ?3, ?4)",
        params![user.map(|u| u.id), user.map(|u| u.username.clone()), action, detail],
    )?;
    Ok(())
}

impl Pos {
    pub fn list_audit(&self, limit: Option<i64>) -> Result<Vec<AuditEntry>> {
        self.admin()?;
        let conn = self.conn()?;
        let limit = limit.unwrap_or(300).clamp(1, 5000);
        let mut stmt = conn.prepare(&format!(
            "SELECT id, username, action, detail, created_at FROM audit_log ORDER BY id DESC LIMIT {limit}"
        ))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(AuditEntry {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    action: r.get(2)?,
                    detail: r.get(3)?,
                    created_at: r.get(4)?,
                    title: String::new(),
                    summary: String::new(),
                    level: String::new(),
                    category: String::new(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let currency: String = conn
            .query_row("SELECT value FROM settings WHERE key = 'currency'", [], |r| r.get(0))
            .unwrap_or_default();
        Ok(rows
            .into_iter()
            .map(|mut e| {
                let d = describe(&e.action, &e.detail, e.username.as_deref(), &currency);
                e.title = d.title;
                e.summary = d.summary;
                e.level = d.level.into();
                e.category = d.category.into();
                e
            })
            .collect())
    }
}

/// Texto claro para el usuario final de un evento de la bitácora.
pub struct Described {
    pub title: String,
    pub summary: String,
    pub level: &'static str,
    pub category: &'static str,
}

fn money(cents: i64, cur: &str) -> String {
    let neg = cents < 0;
    let a = cents.unsigned_abs();
    let int = (a / 100).to_string();
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}${out}.{:02}{}", if neg { "-" } else { "" }, a % 100, if cur.is_empty() { String::new() } else { format!(" {cur}") })
}

/// Importe (texto decimal) que sigue a `key`, en centavos.
fn num_after(text: &str, key: &str) -> Option<i64> {
    let i = text.find(key)? + key.len();
    let rest = text[i..].trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(rest.len());
    crate::money::parse(&rest[..end])
}

fn method_name(m: &str) -> &str {
    match m {
        "cash" => "efectivo",
        "card" => "tarjeta",
        "transfer" => "transferencia",
        "mixed" => "pago mixto",
        o => o,
    }
}

fn role_name(r: &str) -> &str {
    match r {
        "admin" => "administrador",
        "cashier" => "cajero",
        o => o,
    }
}

fn kind_name(k: &str) -> &str {
    match k {
        "adjustment" | "adjust" => "ajuste",
        "purchase" | "in" => "entrada de mercancía",
        "loss" | "waste" => "merma",
        "initial" => "inventario inicial",
        "return" => "devolución",
        o => o,
    }
}

/// Entiende tanto el formato actual como el de registros antiguos; si no reconoce algo, lo muestra tal cual.
pub fn describe(action: &str, detail: &str, username: Option<&str>, currency: &str) -> Described {
    let d = detail.trim();
    let who = username.unwrap_or("Alguien");
    let (title, summary, level, category): (&str, String, &'static str, &'static str) = match action {
        "setup" => ("Instalación inicial", format!("{who} creó la cuenta de administrador y dejó el sistema listo para usarse."), "ok", "Sistema"),
        "db.migrate" => ("Datos actualizados", "Se actualizaron los datos de una versión anterior del programa. Se conservaron productos, ventas y clientes, y se guardó una copia previa.".into(), "info", "Sistema"),
        "login" => ("Inicio de sesión", format!("{who} entró al sistema."), "info", "Sesión"),
        "logout" => ("Cierre de sesión", format!("{who} salió del sistema."), "info", "Sesión"),
        "login.failed" => (
            "Intento de acceso fallido",
            if d.is_empty() { "Alguien intentó entrar con usuario o contraseña incorrectos.".into() } else { format!("Se intentó entrar como «{d}» con usuario o contraseña incorrectos.") },
            "alert",
            "Sesión",
        ),
        "login.lockout" => (
            "Usuario bloqueado temporalmente",
            format!("Por demasiados intentos fallidos, el usuario «{d}» quedó bloqueado unos segundos."),
            "alert",
            "Sesión",
        ),
        "password.change" => ("Contraseña cambiada", format!("{who} cambió su propia contraseña."), "info", "Usuarios"),
        "admin.reset" => (
            "Contraseña de administrador restablecida",
            format!("Se restableció la contraseña del administrador «{d}» desde la pantalla de acceso, sin sesión iniciada."),
            "alert",
            "Usuarios",
        ),
        "user.save" => {
            let (name, role) = match d.rsplit_once(" (") {
                Some((n, r)) => (n, role_name(r.trim_end_matches(')'))),
                None => (d, ""),
            };
            (
                "Usuario guardado",
                if role.is_empty() { format!("{who} creó o modificó al usuario «{name}».") } else { format!("{who} creó o modificó al usuario «{name}» (rol: {role}).") },
                "warn",
                "Usuarios",
            )
        }
        "cash.open" => {
            let fondo = num_after(d, "fondo").map(|v| money(v, currency)).unwrap_or_else(|| "—".into());
            let ses = d.split(',').next().unwrap_or("").trim();
            ("Caja abierta", format!("{who} abrió la caja ({ses}) con un fondo inicial de {fondo}."), "ok", "Caja")
        }
        "cash.movement" => {
            let (kind, rest) = d.split_once(' ').unwrap_or((d, ""));
            let (amt, reason) = rest.split_once(':').unwrap_or((rest, ""));
            let amount = crate::money::parse(amt).map(|v| money(v, currency)).unwrap_or_else(|| amt.trim().to_string());
            let reason = reason.trim();
            let why = if reason.is_empty() { String::new() } else { format!(" Motivo: {reason}.") };
            if kind == "in" {
                ("Entrada de efectivo", format!("{who} metió {amount} a la caja.{why}"), "info", "Caja")
            } else {
                ("Retiro de efectivo", format!("{who} sacó {amount} de la caja.{why}"), "warn", "Caja")
            }
        }
        "cash.close" => {
            let ses = d.split(':').next().unwrap_or("");
            let exp = num_after(d, "esperado");
            let cnt = num_after(d, "contado");
            let diff = num_after(d, "diferencia");
            match (exp, cnt, diff) {
                (Some(e), Some(c), Some(df)) => {
                    let (tail, level) = if df == 0 {
                        ("El arqueo cuadró.".to_string(), "ok")
                    } else if df > 0 {
                        (format!("Sobran {}.", money(df, currency)), "warn")
                    } else {
                        (format!("Faltan {}.", money(-df, currency)), "warn")
                    };
                    ("Caja cerrada", format!("{who} cerró la {ses}. Debía haber {}, se contaron {}. {tail}", money(e, currency), money(c, currency)), level, "Caja")
                }
                _ => ("Caja cerrada", format!("{who} cerró la caja. {d}"), "info", "Caja"),
            }
        }
        "sale.create" => {
            let folio = d.split(' ').next().unwrap_or("");
            let total = num_after(d, "total").map(|v| money(v, currency)).unwrap_or_default();
            let method = d.rsplit_once('(').map(|(_, m)| method_name(m.trim_end_matches(')'))).unwrap_or("");
            let pay = if method.is_empty() { String::new() } else { format!(" Pagó con {method}.") };
            ("Venta registrada", format!("{who} vendió {folio} por {total}.{pay}"), "ok", "Ventas")
        }
        "sale.cancel" => {
            let (folio, reason) = d.split_once(':').unwrap_or((d, ""));
            let why = if reason.trim().is_empty() { " No se indicó motivo.".to_string() } else { format!(" Motivo: {}.", reason.trim()) };
            ("Venta cancelada", format!("{who} canceló la venta {}. Los productos regresaron al inventario.{why}", folio.trim()), "warn", "Ventas")
        }
        "stock.adjust" => {
            let (name, rest) = d.rsplit_once(": ").unwrap_or((d, ""));
            let (delta, kind) = rest.split_once(' ').unwrap_or((rest, ""));
            let kind = kind_name(kind.trim_matches(|c| c == '(' || c == ')'));
            let delta_n: f64 = delta.parse().unwrap_or(0.0);
            let verbo = if delta_n < 0.0 { "restó" } else { "sumó" };
            (
                "Inventario ajustado",
                format!("{who} {verbo} {} unidad(es) a «{name}» ({kind}).", delta.trim_start_matches(['+', '-'])),
                "warn",
                "Inventario",
            )
        }
        "product.create" => ("Producto creado", format!("{who} agregó el producto {d}."), "ok", "Catálogo"),
        "product.update" => ("Producto modificado", format!("{who} modificó el producto {d}."), "info", "Catálogo"),
        "product.deactivate" => ("Producto desactivado", format!("{who} desactivó el producto {d}. Ya no aparece para vender; su historial se conserva."), "warn", "Catálogo"),
        "category.create" => ("Categoría creada", format!("{who} creó la categoría «{d}»."), "ok", "Catálogo"),
        "category.delete" => ("Categoría eliminada", format!("{who} eliminó la categoría #{d}. Sus productos quedaron sin categoría."), "warn", "Catálogo"),
        "customer.save" => ("Cliente guardado", format!("{who} guardó al cliente {d}."), "info", "Clientes"),
        "customer.delete" => ("Cliente eliminado", format!("{who} eliminó al cliente {d}. Sus ventas se conservan."), "warn", "Clientes"),
        "settings.save" => ("Ajustes guardados", format!("{who} guardó la configuración del negocio ({d})."), "warn", "Sistema"),
        "backup.create" => ("Respaldo creado", format!("{who} guardó una copia de seguridad en: {d}"), "ok", "Sistema"),
        "backup.restore" => ("Respaldo restaurado", format!("Se reemplazaron todos los datos con los de un respaldo ({d})."), "alert", "Sistema"),
        "profile.import" => ("Perfil importado", format!("{who} importó un perfil: {d}."), "warn", "Sistema"),
        "profile.export" => ("Perfil exportado", format!("{who} exportó el catálogo y los ajustes."), "info", "Sistema"),
        other => ("Evento del sistema", if d.is_empty() { format!("{who}: {other}") } else { format!("{who}: {other} — {d}") }, "info", "Sistema"),
    };
    Described { title: title.into(), summary, level, category }
}
