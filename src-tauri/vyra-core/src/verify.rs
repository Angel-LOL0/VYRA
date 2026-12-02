use crate::{money::fmt, Issue, Pos, Result, VerifyReport};


fn issue(issues: &mut Vec<Issue>, kind: &str, reference: impl Into<String>, detail: impl Into<String>) {
    issues.push(Issue { kind: kind.into(), reference: reference.into(), detail: detail.into() });
}

impl Pos {
    /// <<Comprobar que todos los movimientos coinciden»: recalcula desde los registros primarios y
    /// compara contra lo almacenado.
    ///
    /// 1. Integridad física de SQLite y llaves foráneas.
    /// 2. Existencia de cada producto = suma de sus movimientos de inventario (kardex).
    /// 3. Cada venta: partidas − descuento = total; subtotal + impuesto = total; el pago cuadra
    ///    con el total, lo recibido y el cambio; está ligada a una caja.
    /// 4. Cada venta: movimientos de inventario netos = −(unidades vendidas) si está completada, 0 si fue cancelada.
    /// 5. Cada caja cerrada: esperado = fondo + ventas en efectivo + entradas − retiros, y
    ///    diferencia = contado − esperado.
    pub fn verify_integrity(&self) -> Result<VerifyReport> {
        self.admin()?;
        let conn = self.conn()?;
        let mut issues: Vec<Issue> = Vec::new();

        // 1) Integridad
        let ic: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if ic != "ok" {
            issue(&mut issues, "sqlite", "integrity_check", ic);
        }
        let fk_bad = {
            let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
            let n = stmt.query_map([], |_| Ok(()))?.count();
            n
        };
        if fk_bad > 0 {
            issue(&mut issues, "foreign_key", "foreign_key_check", format!("{fk_bad} referencias rotas"));
        }

        // 2) Existencias vs kardex
        let mut checked_products = 0;
        {
            let mut stmt = conn.prepare(
                "SELECT p.id, p.name, p.stock, \
                 COALESCE((SELECT SUM(m.quantity) FROM stock_movements m WHERE m.product_id = p.id), 0) \
                 FROM products p WHERE p.track_stock = 1",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?, r.get::<_, f64>(3)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for (id, name, stock, kardex) in rows {
                checked_products += 1;
                if (stock - kardex).abs() > 0.0001 {
                    issue(
                        &mut issues,
                        "stock",
                        format!("producto #{id} {name}"),
                        format!("existencia {stock} ≠ suma de movimientos {kardex}"),
                    );
                }
                if stock < -0.0001 {
                    issue(&mut issues, "stock", format!("producto #{id} {name}"), format!("existencia negativa ({stock})"));
                }
            }
        }

        // 3 y 4) Ventas
        let mut checked_sales = 0;
        {
            let mut stmt = conn.prepare(
                "SELECT s.id, s.folio, s.status, s.subtotal, s.tax, s.total, s.discount, s.amount_paid, s.change_amount, \
                 s.cash_session_id, \
                 COALESCE((SELECT SUM(total) FROM sale_items WHERE sale_id = s.id), 0), \
                 COALESCE((SELECT SUM(amount) FROM payments WHERE sale_id = s.id), 0), \
                 COALESCE((SELECT SUM(tendered) FROM payments WHERE sale_id = s.id), 0), \
                 COALESCE((SELECT SUM(change_amount) FROM payments WHERE sale_id = s.id), 0), \
                 (SELECT COUNT(*) FROM payments WHERE sale_id = s.id), \
                 COALESCE((SELECT SUM(quantity) FROM stock_movements WHERE sale_id = s.id), 0), \
                 COALESCE((SELECT SUM(quantity) FROM sale_items WHERE sale_id = s.id AND tracked = 1), 0) \
                 FROM sales s",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, i64>(5)?,
                        r.get::<_, i64>(6)?,
                        r.get::<_, i64>(7)?,
                        r.get::<_, i64>(8)?,
                        r.get::<_, Option<i64>>(9)?,
                        r.get::<_, i64>(10)?,
                        r.get::<_, i64>(11)?,
                        r.get::<_, i64>(12)?,
                        r.get::<_, i64>(13)?,
                        r.get::<_, i64>(14)?,
                        r.get::<_, f64>(15)?,
                        r.get::<_, f64>(16)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for (id, folio, status, subtotal, tax, total, discount, paid, change, session, items, pay, tendered, pchange, npay, stock_net, tracked_qty) in rows {
                checked_sales += 1;
                let who = format!("venta {folio} (#{id})");
                if items - discount != total {
                    issue(&mut issues, "sale.total", &who, format!("partidas {} − descuento {} ≠ total {}", fmt(items), fmt(discount), fmt(total)));
                }
                if subtotal + tax != total {
                    issue(&mut issues, "sale.tax", &who, format!("subtotal {} + impuesto {} ≠ total {}", fmt(subtotal), fmt(tax), fmt(total)));
                }
                if npay != 1 {
                    issue(&mut issues, "sale.payment", &who, format!("tiene {npay} pagos registrados (se esperaba 1)"));
                } else {
                    if pay != total {
                        issue(&mut issues, "sale.payment", &who, format!("pago {} ≠ total {}", fmt(pay), fmt(total)));
                    }
                    if tendered != paid || pchange != change {
                        issue(&mut issues, "sale.payment", &who, "recibido/cambio de la venta no coincide con el pago".to_string());
                    }
                    if tendered - pchange != total {
                        issue(&mut issues, "sale.payment", &who, "recibido − cambio ≠ total".to_string());
                    }
                }
                if session.is_none() {
                    issue(&mut issues, "sale.session", &who, "no está ligada a ninguna caja".to_string());
                }
                let expected_net = if status == "completed" { -tracked_qty } else { 0.0 };
                if (stock_net - expected_net).abs() > 0.0001 {
                    issue(
                        &mut issues,
                        "sale.stock",
                        &who,
                        format!("movimientos de inventario {stock_net} ≠ esperado {expected_net} ({status})"),
                    );
                }
            }
        }

        // 5) Cajas cerradas
        let mut checked_sessions = 0;
        {
            let mut stmt = conn.prepare(
                "SELECT cs.id, cs.opening_amount, cs.expected_amount, cs.closing_amount, cs.difference, \
                 COALESCE((SELECT SUM(total) FROM sales WHERE cash_session_id = cs.id AND status='completed' AND payment_method='cash'), 0), \
                 COALESCE((SELECT SUM(amount) FROM cash_movements WHERE session_id = cs.id AND kind='in'), 0), \
                 COALESCE((SELECT SUM(amount) FROM cash_movements WHERE session_id = cs.id AND kind='out'), 0) \
                 FROM cash_sessions cs WHERE cs.status = 'closed'",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, Option<i64>>(4)?,
                        r.get::<_, i64>(5)?,
                        r.get::<_, i64>(6)?,
                        r.get::<_, i64>(7)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for (id, opening, expected, closing, diff, cash_sales, cin, cout) in rows {
                checked_sessions += 1;
                let who = format!("caja #{id}");
                let recomputed = opening + cash_sales + cin - cout;
                match (expected, closing, diff) {
                    (Some(e), Some(c), Some(d)) => {
                        if e != recomputed {
                            issue(&mut issues, "cash.expected", &who, format!("esperado guardado {} ≠ recalculado {}", fmt(e), fmt(recomputed)));
                        }
                        if c - e != d {
                            issue(&mut issues, "cash.difference", &who, format!("contado {} − esperado {} ≠ diferencia {}", fmt(c), fmt(e), fmt(d)));
                        }
                    }
                    _ => issue(&mut issues, "cash.closing", &who, "caja cerrada sin datos de arqueo".to_string()),
                }
            }
        }

        Ok(VerifyReport {
            ok: issues.is_empty(),
            checked_products,
            checked_sales,
            checked_sessions,
            issues,
        })
    }
}
