use crate::audit::audit;
use crate::error::forbidden;
use crate::{money, nz, CashMovement, CashSession, CashSummary, Pos, Result, Role, User};
use rusqlite::{params, Connection, OptionalExtension, Row};

const SESSION_SELECT: &str = "SELECT cs.id, cs.opened_at, cs.closed_at, cs.opened_by, u.display_name, \
     cs.opening_amount, cs.closing_amount, cs.expected_amount, cs.difference, cs.status, cs.note \
     FROM cash_sessions cs LEFT JOIN users u ON u.id = cs.opened_by";

fn map_session(r: &Row) -> rusqlite::Result<CashSession> {
    Ok(CashSession {
        id: r.get(0)?,
        opened_at: r.get(1)?,
        closed_at: r.get(2)?,
        opened_by: r.get(3)?,
        opened_by_name: r.get(4)?,
        opening_amount: r.get(5)?,
        closing_amount: r.get(6)?,
        expected_amount: r.get(7)?,
        difference: r.get(8)?,
        status: r.get(9)?,
        note: r.get(10)?,
    })
}

fn open_session(conn: &Connection) -> Result<Option<CashSession>> {
    Ok(conn
        .query_row(
            &format!("{SESSION_SELECT} WHERE cs.status = 'open' ORDER BY cs.id DESC LIMIT 1"),
            [],
            map_session,
        )
        .optional()?)
}

fn sum_sales(conn: &Connection, session_id: i64, method: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(total), 0) FROM sales \
         WHERE cash_session_id = ?1 AND status = 'completed' AND payment_method = ?2",
        params![session_id, method],
        |r| r.get(0),
    )?)
}

fn sum_movements(conn: &Connection, session_id: i64, kind: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(amount), 0) FROM cash_movements WHERE session_id = ?1 AND kind = ?2",
        params![session_id, kind],
        |r| r.get(0),
    )?)
}

pub(crate) fn summarize(conn: &Connection, session_id: i64) -> Result<CashSummary> {
    let session = conn
        .query_row(&format!("{SESSION_SELECT} WHERE cs.id = ?1"), params![session_id], map_session)
        .optional()?
        .ok_or("Sesión de caja no encontrada")?;
    let cash_sales = sum_sales(conn, session_id, "cash")?;
    let card_sales = sum_sales(conn, session_id, "card")?;
    let transfer_sales = sum_sales(conn, session_id, "transfer")?;
    let cash_in = sum_movements(conn, session_id, "in")?;
    let cash_out = sum_movements(conn, session_id, "out")?;
    let expected = [session.opening_amount, cash_sales, cash_in]
        .iter()
        .try_fold(0i64, |a, v| a.checked_add(*v))
        .and_then(|t| t.checked_sub(cash_out))
        .ok_or("El efectivo esperado en caja desborda el máximo permitido")?;
    let sales_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sales WHERE cash_session_id = ?1 AND status = 'completed'",
        params![session_id],
        |r| r.get(0),
    )?;

    let mut stmt = conn.prepare(
        "SELECT m.id, m.kind, m.amount, m.reason, u.display_name, m.created_at \
         FROM cash_movements m LEFT JOIN users u ON u.id = m.user_id \
         WHERE m.session_id = ?1 ORDER BY m.id DESC",
    )?;
    let movements = stmt
        .query_map(params![session_id], |r| {
            Ok(CashMovement {
                id: r.get(0)?,
                kind: r.get(1)?,
                amount: r.get(2)?,
                reason: r.get(3)?,
                user_name: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(CashSummary {
        session,
        cash_sales,
        card_sales,
        transfer_sales,
        cash_in,
        cash_out,
        expected,
        sales_count,
        movements,
    })
}

fn can_see_session(user: &User, session: &CashSession) -> bool {
    user.role == Role::Admin || session.opened_by == Some(user.id)
}

impl Pos {
    pub fn get_cash_session(&self) -> Result<Option<CashSession>> {
        self.user()?;
        let conn = self.conn()?;
        open_session(&conn)
    }

    /// Abre la caja con un fondo inicial. Solo puede haber una caja abierta a la vez.
    pub fn open_cash(&self, opening_amount: i64) -> Result<CashSession> {
        let user = self.user()?;
        money::check(opening_amount, "El fondo inicial")?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        if open_session(&tx)?.is_some() {
            return Err("Ya hay una caja abierta".into());
        }
        tx.execute(
            "INSERT INTO cash_sessions (opening_amount, opened_by, status) VALUES (?1, ?2, 'open')",
            params![opening_amount, user.id],
        )?;
        let id = tx.last_insert_rowid();
        audit(&tx, Some(&user), "cash.open", &format!("sesión #{id}, fondo {}", money::fmt(opening_amount)))?;
        let session = tx.query_row(&format!("{SESSION_SELECT} WHERE cs.id = ?1"), params![id], map_session)?;
        tx.commit()?;
        Ok(session)
    }

    pub fn cash_summary(&self, session_id: i64) -> Result<CashSummary> {
        let user = self.user()?;
        let conn = self.conn()?;
        let summary = summarize(&conn, session_id)?;
        if !can_see_session(&user, &summary.session) {
            return forbidden("Solo puedes consultar las cajas que tú abriste");
        }
        Ok(summary)
    }

    /// `kind`: "in" (entrada de efectivo) o "out" (retiro / gasto). No se puede retirar más
    /// efectivo del que hay en caja.
    pub fn add_cash_movement(&self, kind: &str, amount: i64, reason: &str) -> Result<()> {
        let user = self.user()?;
        if kind != "in" && kind != "out" {
            return Err("Tipo de movimiento no válido".into());
        }
        if amount <= 0 {
            return Err("El monto debe ser mayor a cero".into());
        }
        let amount = money::check(amount, "El importe")?;
        let reason = nz(Some(reason.to_string())).ok_or("Indica el motivo del movimiento")?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let session = open_session(&tx)?.ok_or("No hay una caja abierta")?;
        let summary = summarize(&tx, session.id)?;
        if kind == "in" && summary.expected.saturating_add(amount) > money::MAX_MONEY {
            return Err(format!("El efectivo en caja no puede superar {}", money::fmt(money::MAX_MONEY)).into());
        }
        if kind == "out" {
            if amount > summary.expected {
                return Err(format!("No hay suficiente efectivo en caja (disponible: {})", money::fmt(summary.expected)).into());
            }
        }
        tx.execute(
            "INSERT INTO cash_movements (session_id, user_id, kind, amount, reason) VALUES (?1,?2,?3,?4,?5)",
            params![session.id, user.id, kind, amount, reason],
        )?;
        audit(&tx, Some(&user), "cash.movement", &format!("{kind} {}: {reason}", money::fmt(amount)))?;
        tx.commit()?;
        Ok(())
    }

    /// Cierra la caja y realiza el arqueo: efectivo esperado vs. efectivo contado.
    /// Si hay diferencia se exige una observación. Un cajero solo puede cerrar la caja que abrió.
    pub fn close_cash(&self, counted: i64, note: Option<String>) -> Result<CashSummary> {
        let user = self.user()?;
        let counted = money::check(counted, "El efectivo contado")?;
        let note = nz(note);
        let summary = {
            let mut conn = self.conn()?;
            let tx = conn.transaction()?;
            let session = open_session(&tx)?.ok_or("No hay una caja abierta")?;
            if !can_see_session(&user, &session) {
                return forbidden("Solo quien abrió la caja o un administrador puede cerrarla");
            }
            let before = summarize(&tx, session.id)?;
            let diff = counted - before.expected;
            if diff != 0 && note.is_none() {
                return Err(format!(
                    "Hay una diferencia de {} en el arqueo: escribe una observación para cerrar",
                    money::fmt_signed(diff)
                )
                .into());
            }
            tx.execute(
                "UPDATE cash_sessions SET status='closed', closed_at=datetime('now','localtime'), closed_by=?1, \
                 closing_amount=?2, expected_amount=?3, difference=?4, note=?5 WHERE id=?6",
                params![user.id, counted, before.expected, diff, note, session.id],
            )?;
            audit(
                &tx,
                Some(&user),
                "cash.close",
                &format!(
                    "sesión #{}: esperado {}, contado {}, diferencia {}",
                    session.id,
                    money::fmt(before.expected),
                    money::fmt(counted),
                    money::fmt_signed(diff)
                ),
            )?;
            let summary = summarize(&tx, session.id)?;
            tx.commit()?;
            summary
        };
        // Respaldo automático al cerrar la caja. Es un extra: si falla, el cierre ya está guardado.
        let _ = self.auto_backup();
        Ok(summary)
    }

    pub fn list_cash_sessions(&self, limit: Option<i64>) -> Result<Vec<CashSession>> {
        let user = self.user()?;
        let conn = self.conn()?;
        let limit = limit.unwrap_or(50).clamp(1, 500);
        let rows = if user.role == Role::Admin {
            let mut stmt = conn.prepare(&format!("{SESSION_SELECT} ORDER BY cs.id DESC LIMIT {limit}"))?;
            let r = stmt.query_map([], map_session)?.collect::<rusqlite::Result<Vec<_>>>()?;
            r
        } else {
            let mut stmt = conn.prepare(&format!(
                "{SESSION_SELECT} WHERE cs.opened_by = ?1 ORDER BY cs.id DESC LIMIT {limit}"
            ))?;
            let r = stmt.query_map(params![user.id], map_session)?.collect::<rusqlite::Result<Vec<_>>>()?;
            r
        };
        Ok(rows)
    }
}
