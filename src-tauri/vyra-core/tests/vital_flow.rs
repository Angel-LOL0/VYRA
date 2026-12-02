mod common;
use common::*;

/// Las 8 funciones vitales, de punta a punta y en orden:
/// crear producto → abrir caja → registrar venta → descontar existencias → registrar pago →
/// cerrar caja → consultar historial → comprobar que todos los movimientos coinciden.
#[test]
fn flujo_vital_completo() {
    let env = install();
    let pos = &env.pos;

    // 1) Crear un producto
    let cola = product(pos, "Refresco", 116.0, 60.0, 10.0);
    let p = find(pos, cola);
    assert_eq!(p.stock, 10.0);
    assert_eq!(env.count("stock_movements"), 1, "el stock inicial queda en el kardex");

    // No se puede vender sin caja abierta
    let err = pos.create_sale(sale_input(pos, &[(cola, 1.0)], "cash", 200.0)).unwrap_err();
    assert!(err.to_string().contains("Abre la caja"), "{err}");

    // 2) Abrir una caja
    let session = pos.open_cash(c(500.0)).unwrap();
    assert_eq!(session.status, "open");
    assert!(pos.open_cash(c(100.0)).is_err(), "solo puede haber una caja abierta");

    // 3-5) Registrar la venta, descontar existencias y registrar el pago
    let sale = sell(pos, &[(cola, 2.0)], "cash", 300.0);
    assert_eq!(sale.sale.folio, "V-000001");
    approx(sale.sale.total, 232.0);
    approx(sale.sale.tax, 32.0);
    approx(sale.sale.subtotal, 200.0);
    approx(sale.sale.change_amount, 68.0);
    assert_eq!(sale.payments.len(), 1);
    assert_eq!(sale.payments[0].method, "cash");
    approx(sale.payments[0].amount, 232.0);
    approx(sale.payments[0].tendered, 300.0);
    assert_eq!(stock_of(pos, cola), 8.0);

    // 6) Cerrar la caja (esperado = 500 + 232)
    let summary = pos.cash_summary(session.id).unwrap();
    approx(summary.expected, 732.0);
    let closed = pos.close_cash(c(732.0), None).unwrap();
    assert_eq!(closed.session.status, "closed");
    approx(closed.session.difference.unwrap(), 0.0);
    assert!(pos.get_cash_session().unwrap().is_none());

    // 7) Consultar el historial
    let history = pos.list_sales(None, None, None).unwrap();
    assert_eq!(history.len(), 1);
    let detail = pos.get_sale(history[0].id).unwrap();
    assert_eq!(detail.items.len(), 1);
    assert_eq!(detail.items[0].quantity, 2.0);
    assert_eq!(pos.list_cash_sessions(None).unwrap().len(), 1);
    let kardex = pos.list_stock_movements(Some(cola), None).unwrap();
    assert_eq!(kardex.len(), 2); // inicial + venta
    assert!(kardex.iter().any(|m| m.kind == "sale" && m.quantity == -2.0));

    // Después de cerrar, no se puede seguir vendiendo
    assert!(pos.create_sale(sale_input(pos, &[(cola, 1.0)], "cash", 200.0)).is_err());

    // 8) Comprobar que todos los movimientos coinciden
    let report = pos.verify_integrity().unwrap();
    assert!(report.ok, "{:#?}", report.issues);
    assert_eq!(report.checked_products, 1);
    assert_eq!(report.checked_sales, 1);
    assert_eq!(report.checked_sessions, 1);
}
