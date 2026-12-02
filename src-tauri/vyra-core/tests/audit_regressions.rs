//! Regresiones de la auditoría de `money.rs` / `db.rs`.
mod common;
use common::*;

#[test]
fn tasa_de_impuesto_invalida_en_la_bd_devuelve_error_no_panica() {
    for rate in [-100.0, 100.01, 1e18] {
        let env = install();
        let p = product(&env.pos, "Raro", 100.0, 10.0, 10.0);
        env.pos.open_cash(0).unwrap();
        env.raw()
            .execute("UPDATE products SET tax_rate = ?1 WHERE id = ?2", rusqlite::params![rate, p])
            .unwrap();

        // Antes del arreglo esto panicaba en money.rs (debug_assert o desborde de i64).
        let err = env
            .pos
            .create_sale(sale_input(&env.pos, &[(p, 1.0)], "card", 0.0))
            .err()
            .unwrap_or_else(|| panic!("tax_rate={rate} debería dar error, no éxito"));
        assert!(err.to_string().contains("impuesto"), "tax_rate={rate}: {err}");
        assert!(env.pos.list_sales(None, None, None).unwrap().is_empty());
    }
}
