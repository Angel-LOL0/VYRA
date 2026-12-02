use crate::audit::audit;
use crate::{nz, round_qty, Pos, Result, StockMovement};
use rusqlite::{params, OptionalExtension};

impl Pos {
    /// Ajusta existencias (solo administradores). `kind`:
    ///  - "purchase":   entrada de mercancía (suma |quantity|)
    ///  - "waste":      merma / salida (resta |quantity|)
    ///  - "adjustment": ajuste manual con signo (+/-) para corregir conteos
    pub fn adjust_stock(&self, product_id: i64, quantity: f64, kind: &str, note: Option<String>) -> Result<()> {
        let admin = self.admin()?;
        if quantity == 0.0 || !quantity.is_finite() {
            return Err("La cantidad no es válida".into());
        }
        let delta = match kind {
            "purchase" => quantity.abs(),
            "waste" => -quantity.abs(),
            "adjustment" => quantity,
            _ => return Err("Tipo de movimiento no válido".into()),
        };

        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let row: Option<(f64, bool, String)> = tx
            .query_row(
                "SELECT stock, track_stock, name FROM products WHERE id = ?1",
                params![product_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (current, tracked, name) = row.ok_or("Producto no encontrado")?;
        if !tracked {
            return Err("Este producto no controla existencias".into());
        }
        if current + delta < -0.000001 {
            return Err(format!("La existencia no puede quedar negativa (actual: {current})").into());
        }
        tx.execute(
            "UPDATE products SET stock = ?1 WHERE id = ?2",
            params![round_qty(current + delta), product_id],
        )?;
        tx.execute(
            "INSERT INTO stock_movements (product_id, user_id, kind, quantity, note) VALUES (?1,?2,?3,?4,?5)",
            params![product_id, admin.id, kind, delta, nz(note)],
        )?;
        audit(&tx, Some(&admin), "stock.adjust", &format!("{name}: {delta:+} ({kind})"))?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_stock_movements(&self, product_id: Option<i64>, limit: Option<i64>) -> Result<Vec<StockMovement>> {
        self.admin()?;
        let conn = self.conn()?;
        let limit = limit.unwrap_or(200).clamp(1, 5000);
        let mut sql = String::from(
            "SELECT m.id, m.product_id, p.name, m.kind, m.quantity, m.note, u.display_name, m.created_at \
             FROM stock_movements m JOIN products p ON p.id = m.product_id \
             LEFT JOIN users u ON u.id = m.user_id",
        );
        if product_id.is_some() {
            sql.push_str(" WHERE m.product_id = ?1");
        }
        sql.push_str(&format!(" ORDER BY m.id DESC LIMIT {limit}"));
        let mut stmt = conn.prepare(&sql)?;
        let map = |r: &rusqlite::Row| -> rusqlite::Result<StockMovement> {
            Ok(StockMovement {
                id: r.get(0)?,
                product_id: r.get(1)?,
                product_name: r.get(2)?,
                kind: r.get(3)?,
                quantity: r.get(4)?,
                note: r.get(5)?,
                user_name: r.get(6)?,
                created_at: r.get(7)?,
            })
        };
        let rows = match product_id {
            Some(pid) => stmt.query_map(params![pid], map)?.collect::<rusqlite::Result<Vec<_>>>()?,
            None => stmt.query_map([], map)?.collect::<rusqlite::Result<Vec<_>>>()?,
        };
        Ok(rows)
    }
}
