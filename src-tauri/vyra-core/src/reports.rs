use crate::{money, Dashboard, DayTotal, PaymentTotal, Pos, Report, ReportTotals, Result, TopProduct};
use rusqlite::params;

/// Filtro "últimos N días" (incluye hoy). El parámetro ?1 es el número de días.
const SINCE: &str = "date(s.created_at) >= date('now','localtime','-' || (?1 - 1) || ' day')";

impl Pos {
    pub fn get_dashboard(&self) -> Result<Dashboard> {
        self.admin()?;
        let conn = self.conn()?;
        let (today_total, today_count): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(total),0), COUNT(*) FROM sales \
             WHERE status='completed' AND date(created_at) = date('now','localtime')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let month_total: i64 = conn.query_row(
            "SELECT COALESCE(SUM(total),0) FROM sales WHERE status='completed' \
             AND strftime('%Y-%m', created_at) = strftime('%Y-%m','now','localtime')",
            [],
            |r| r.get(0),
        )?;
        let low_stock_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM products WHERE active=1 AND track_stock=1 AND stock <= min_stock",
            [],
            |r| r.get(0),
        )?;
        // Valor del inventario: costo × existencia, redondeado a centavos por producto.
        let inventory_value: i64 = {
            let mut stmt = conn.prepare(
                "SELECT stock, cost FROM products WHERE active=1 AND track_stock=1 AND stock > 0",
            )?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, i64>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut sum = 0i64;
            for (stock, cost) in rows {
                sum += money::mul_qty(cost, stock)?;
            }
            sum
        };
        Ok(Dashboard { today_total, today_count, month_total, low_stock_count, inventory_value })
    }

    pub fn get_report(&self, days: i64) -> Result<Report> {
        self.admin()?;
        let days = days.clamp(1, 366);
        let conn = self.conn()?;

        let (total, count, tax, discount): (i64, i64, i64, i64) = conn.query_row(
            &format!(
                "SELECT COALESCE(SUM(total),0), COUNT(*), COALESCE(SUM(tax),0), COALESCE(SUM(discount),0) \
                 FROM sales s WHERE s.status='completed' AND {SINCE}"
            ),
            params![days],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;

        // Utilidad estimada: venta neta de impuesto menos costo (no prorratea el descuento global).
        let profit: i64 = {
            let mut stmt = conn.prepare(&format!(
                "SELECT si.total, si.tax_rate, si.quantity, si.unit_cost \
                 FROM sale_items si JOIN sales s ON s.id = si.sale_id \
                 WHERE s.status='completed' AND {SINCE}"
            ))?;
            let rows = stmt
                .query_map(params![days], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?, r.get::<_, i64>(3)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut sum = 0i64;
            for (line_total, rate, qty, unit_cost) in rows {
                let net = line_total - money::tax_included(line_total, money::rate_bp(rate)?)?;
                let cost = if qty > 0.0 { money::mul_qty(unit_cost, qty)? } else { 0 };
                sum += net - cost;
            }
            sum
        };

        let by_day = {
            let mut stmt = conn.prepare(
                "WITH RECURSIVE d(day) AS ( \
                     SELECT date('now','localtime','-' || (?1 - 1) || ' day') \
                     UNION ALL SELECT date(day,'+1 day') FROM d WHERE day < date('now','localtime') \
                 ) \
                 SELECT d.day, COALESCE(SUM(s.total),0), COUNT(s.id) \
                 FROM d LEFT JOIN sales s ON date(s.created_at) = d.day AND s.status='completed' \
                 GROUP BY d.day ORDER BY d.day",
            )?;
            let rows = stmt
                .query_map(params![days], |r| {
                    Ok(DayTotal { day: r.get(0)?, total: r.get(1)?, count: r.get(2)? })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };

        let top_products = {
            let mut stmt = conn.prepare(&format!(
                "SELECT si.name, SUM(si.quantity), SUM(si.total) \
                 FROM sale_items si JOIN sales s ON s.id = si.sale_id \
                 WHERE s.status='completed' AND {SINCE} \
                 GROUP BY COALESCE(si.product_id, si.name), si.name \
                 ORDER BY SUM(si.total) DESC LIMIT 10"
            ))?;
            let rows = stmt
                .query_map(params![days], |r| {
                    Ok(TopProduct { name: r.get(0)?, quantity: r.get(1)?, total: r.get(2)? })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };

        let by_payment = {
            let mut stmt = conn.prepare(&format!(
                "SELECT s.payment_method, COALESCE(SUM(s.total),0), COUNT(*) FROM sales s \
                 WHERE s.status='completed' AND {SINCE} GROUP BY s.payment_method ORDER BY 2 DESC"
            ))?;
            let rows = stmt
                .query_map(params![days], |r| {
                    Ok(PaymentTotal { method: r.get(0)?, total: r.get(1)?, count: r.get(2)? })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };

        Ok(Report {
            totals: ReportTotals { total, count, tax, discount, profit },
            by_day,
            top_products,
            by_payment,
        })
    }
}
