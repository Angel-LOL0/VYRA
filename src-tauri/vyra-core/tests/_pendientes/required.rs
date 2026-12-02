//! Las 9 pruebas mínimas pedidas. Cada una lleva en su nombre el número del requisito.
mod common;
use common::*;
use vyra_core::*;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::process::Command;

fn expect_forbidden<T: std::fmt::Debug>(what: &str, r: Result<T>) {
    match r {
        Err(Error::Forbidden(_)) => {}
        other => panic!("«{what}» debía ser rechazado con Forbidden, pero devolvió {other:?}"),
    }
}

// ───────────────────────────────────────────────────────────────────────────
// 1. Registrar una venta y comprobar que el inventario disminuye correctamente
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn req1_una_venta_descuenta_exactamente_lo_vendido() {
    let env = install();
    let pos = &env.pos;
    let a = product(pos, "Producto A", "A", 10.0, 4.0, 50.0);
    let b = product(pos, "Producto B", "B", 7.5, 3.0, 20.0);
    let c = product(pos, "Producto C (no vendido)", "C", 3.0, 1.0, 9.0);
    // Un servicio no controla existencias: se vende sin tocar inventario.
    let srv = pos
        .save_product(ProductInput {
            name: "Servicio".into(),
            price: 100.0,
            tax_rate: 16.0,
            track_stock: false,
            active: true,
            ..Default::default()
        })
        .unwrap();
    pos.open_cash(0.0).unwrap();
    let movements_before = pos.list_stock_movements(None, None).unwrap().len();

    let s = pos
        .create_sale(sale("r1", &[(a, 12.0, 10.0), (b, 3.0, 7.5), (srv, 1.0, 100.0)], "card", 0.0))
        .unwrap();
    assert_eq!(s.sale.total, 12.0 * 10.0 + 3.0 * 7.5 + 100.0);

    assert_eq!(stock_of(pos, a), 38.0, "50 − 12");
    assert_eq!(stock_of(pos, b), 17.0, "20 − 3");
    assert_eq!(stock_of(pos, c), 9.0, "el producto no vendido no cambia");
    assert_eq!(stock_of(pos, srv), 0.0, "el servicio no lleva existencias");

    // Quedan exactamente 2 movimientos nuevos (A y B), ligados a la venta, con cantidad negativa.
    let moves = pos.list_stock_movements(None, None).unwrap();
    assert_eq!(moves.len(), movements_before + 2);
    let sale_moves: Vec<_> = moves.iter().filter(|m| m.kind == "sale").collect();
    assert_eq!(sale_moves.len(), 2);
    let by_name: HashMap<_, _> = sale_moves.iter().map(|m| (m.product_name.as_str(), m.quantity)).collect();
    assert_eq!(by_name["Producto A"], -12.0);
    assert_eq!(by_name["Producto B"], -3.0);

    // Varias ventas seguidas acumulan correctamente
    pos.create_sale(sale("r2", &[(a, 8.0, 10.0)], "cash", 100.0)).unwrap();
    pos.create_sale(sale("r3", &[(a, 30.0, 10.0)], "cash", 300.0)).unwrap();
    assert_eq!(stock_of(pos, a), 0.0);
    // Ya no hay existencias: la siguiente venta se rechaza sin tocar nada
    assert!(pos.create_sale(sale("r4", &[(a, 1.0, 10.0)], "cash", 10.0)).is_err());
    assert_eq!(stock_of(pos, a), 0.0);
    assert_coherent(pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 2. Interrumpir una transacción y comprobar que no queda una venta incompleta
// ───────────────────────────────────────────────────────────────────────────
fn assert_nothing_left(env: &Env, product_id: i64, expected_stock: f64) {
    for table in ["sales", "sale_items", "payments"] {
        assert_eq!(count(env, table), 0, "quedaron filas en «{table}»");
    }
    let sale_moves: i64 = {
        let conn = rusqlite::Connection::open(env.db_path()).unwrap();
        conn.query_row("SELECT COUNT(*) FROM stock_movements WHERE kind='sale'", [], |r| r.get(0)).unwrap()
    };
    assert_eq!(sale_moves, 0, "quedaron movimientos de inventario de una venta que no existe");
    let audited: i64 = {
        let conn = rusqlite::Connection::open(env.db_path()).unwrap();
        conn.query_row("SELECT COUNT(*) FROM audit_log WHERE action='sale.create'", [], |r| r.get(0)).unwrap()
    };
    assert_eq!(audited, 0);
    assert_eq!(stock_of(&env.pos, product_id), expected_stock);
}

#[test]
fn req2_un_error_a_mitad_de_la_venta_revierte_todo() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Producto", "P", 10.0, 4.0, 20.0);
    let session = pos.open_cash(100.0).unwrap();

    // Falla después de insertar partidas, y después de descontar inventario
    for fault in [Fault::AfterItems, Fault::AfterStock] {
        let err = pos.create_sale_with_fault(sale("x", &[(p, 5.0, 10.0)], "cash", 50.0), fault).unwrap_err();
        assert!(err.to_string().contains("Fallo simulado"));
        assert_nothing_left(&env, p, 20.0);
    }

    // Pánico justo antes del COMMIT (todo está escrito menos el commit)
    let r = catch_unwind(AssertUnwindSafe(|| {
        pos.create_sale_with_fault(sale("x", &[(p, 5.0, 10.0)], "cash", 50.0), Fault::PanicBeforeCommit)
    }));
    assert!(r.is_err(), "se esperaba un pánico simulado");
    assert_nothing_left(&env, p, 20.0);

    // La caja no se movió y el sistema sigue funcionando (el pánico no dejó nada bloqueado)
    assert_eq!(pos.cash_summary(session.id).unwrap().expected, 100.0);
    let ok = pos.create_sale(sale("x", &[(p, 5.0, 10.0)], "cash", 50.0)).unwrap();
    assert!(!ok.replayed, "el token de un intento fallido no queda 'gastado'");
    assert_eq!(stock_of(pos, p), 15.0);
    assert_coherent(pos);
}

/// Hijo de la prueba siguiente: simula un corte de luz / kill -9 a mitad de una venta.
/// Con la variable de entorno ausente no hace nada (así `cargo test` normal lo ignora).
#[test]
fn crash_child() {
    let Ok(path) = std::env::var("POS_CRASH_DB") else { return };
    let product_id: i64 = std::env::var("POS_CRASH_PRODUCT").unwrap().parse().unwrap();
    // Cualquier pánico mata el proceso AL INSTANTE, sin desenrollar la pila: no hay rollback "limpio".
    std::panic::set_hook(Box::new(|_| std::process::abort()));
    let pos = Pos::open(Path::new(&path), None).unwrap();
    pos.login(ADMIN.0, ADMIN.1).unwrap();
    let _ = pos.create_sale_with_fault(sale("crash", &[(product_id, 5.0, 10.0)], "cash", 50.0), Fault::PanicBeforeCommit);
    unreachable!("el proceso debió morir antes");
}

#[test]
fn req2b_matar_el_proceso_a_mitad_de_la_venta_no_deja_nada() {
    let env = install();
    let p = product(&env.pos, "Producto", "P", 10.0, 4.0, 20.0);
    env.pos.open_cash(100.0).unwrap();

    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crash_child", "--nocapture", "--test-threads=1"])
        .env("POS_CRASH_DB", env.db_path())
        .env("POS_CRASH_PRODUCT", p.to_string())
        .output()
        .unwrap();
    assert!(!out.status.success(), "el proceso hijo debía morir");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(out.status.signal(), Some(6), "debía morir por SIGABRT (muerte abrupta)");
    }

    // Reabrimos la base como si fuera el siguiente arranque de la aplicación
    drop(env.pos);
    let pos = Pos::open(&env.dir.path().join("pos.db"), None).unwrap();
    pos.login(ADMIN.0, ADMIN.1).unwrap();
    assert_eq!(pos.list_sales(None, None, None).unwrap().len(), 0, "quedó una venta a medias");
    assert_eq!(stock_of(&pos, p), 20.0);
    assert_coherent(&pos);
    // ...y se puede seguir vendiendo con el mismo token del intento que murió
    let s = pos.create_sale(sale("crash", &[(p, 5.0, 10.0)], "cash", 50.0)).unwrap();
    assert!(!s.replayed);
    assert_eq!(stock_of(&pos, p), 15.0);
    assert_coherent(&pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 3. Cobrar dos veces la misma operación: no debe duplicar
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn req3_cobrar_dos_veces_la_misma_operacion_no_duplica() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Producto", "P", 10.0, 4.0, 100.0);
    let session = pos.open_cash(0.0).unwrap();

    let first = pos.create_sale(sale("op-1", &[(p, 3.0, 10.0)], "cash", 50.0)).unwrap();
    assert!(!first.replayed);
    // Doble clic / reintento tras un timeout: misma operación
    let again = pos.create_sale(sale("op-1", &[(p, 3.0, 10.0)], "cash", 50.0)).unwrap();
    assert!(again.replayed);
    assert_eq!(again.sale.id, first.sale.id);
    assert_eq!(again.sale.folio, first.sale.folio);
    assert_eq!(count(&env, "sales"), 1);
    assert_eq!(count(&env, "payments"), 1);
    assert_eq!(stock_of(pos, p), 97.0, "el inventario se descontó una sola vez");
    assert_eq!(pos.cash_summary(session.id).unwrap().expected, 30.0, "la caja cobró una sola vez");

    // Un cobro distinto (otro token) sí es una venta nueva
    let other = pos.create_sale(sale("op-2", &[(p, 3.0, 10.0)], "cash", 50.0)).unwrap();
    assert_ne!(other.sale.id, first.sale.id);
    assert_eq!(stock_of(pos, p), 94.0);

    // Un intento rechazado (efectivo insuficiente) no "gasta" el token: se puede reintentar bien
    assert!(pos.create_sale(sale("op-3", &[(p, 1.0, 10.0)], "cash", 5.0)).is_err());
    assert!(pos.create_sale(sale("op-3", &[(p, 1.0, 10.0)], "cash", 10.0)).is_ok());
    // Sin identificador de operación no se cobra
    assert!(pos.create_sale(sale("  ", &[(p, 1.0, 10.0)], "cash", 10.0)).is_err());

    assert_eq!(count(&env, "sales"), 3);
    assert_coherent(pos);
}

#[test]
fn req3b_ocho_cobros_simultaneos_de_la_misma_operacion_producen_una_sola_venta() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Producto", "P", 10.0, 4.0, 100.0);
    pos.open_cash(0.0).unwrap();

    let results: Vec<SaleDetail> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..8)
            .map(|_| s.spawn(|| pos.create_sale(sale("misma-op", &[(p, 4.0, 10.0)], "card", 0.0)).unwrap()))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| !r.replayed).count(), 1, "solo una debe ser la original");
    assert!(results.iter().all(|r| r.sale.id == results[0].sale.id));
    assert_eq!(count(&env, "sales"), 1);
    assert_eq!(stock_of(pos, p), 96.0);
    assert_coherent(pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 4. Cerrar una caja y comprobar el arqueo
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn req4_el_arqueo_cuadra_con_el_efectivo_esperado() {
    let env = install();
    let pos = &env.pos;
    // Producto de $1 para que "cantidad" = importe y las cuentas sean fáciles de auditar.
    let p = product(pos, "Ficha de $1", "F", 1.0, 0.5, 10_000.0);
    let session = pos.open_cash(200.0).unwrap();

    pos.create_sale(sale("a1", &[(p, 50.0, 1.0)], "cash", 100.0)).unwrap(); // efectivo 50
    pos.create_sale(sale("a2", &[(p, 75.5, 1.0)], "cash", 80.0)).unwrap(); // efectivo 75.50
    pos.create_sale(sale("a3", &[(p, 120.0, 1.0)], "cash", 120.0)).unwrap(); // efectivo 120
    pos.create_sale(sale("a4", &[(p, 300.0, 1.0)], "card", 0.0)).unwrap(); // tarjeta: no entra al cajón
    pos.create_sale(sale("a5", &[(p, 80.0, 1.0)], "transfer", 0.0)).unwrap(); // transferencia: tampoco
    let cancelada = pos.create_sale(sale("a6", &[(p, 99.0, 1.0)], "cash", 99.0)).unwrap();
    pos.cancel_sale(cancelada.sale.id, Some("cliente se arrepintió".into())).unwrap(); // no cuenta
    pos.add_cash_movement("in", 40.0, "Cambio para el cajón").unwrap();
    pos.add_cash_movement("out", 60.0, "Pago a proveedor de agua").unwrap();
    assert!(pos.add_cash_movement("out", 10_000.0, "Retiro imposible").is_err(), "no se retira lo que no hay");

    // Esperado calculado por la prueba, de forma independiente al sistema:
    let esperado = 200.0 + (50.0 + 75.5 + 120.0) + 40.0 - 60.0; // = 425.5
    let sum = pos.cash_summary(session.id).unwrap();
    assert_eq!(sum.expected, esperado);
    assert_eq!(sum.cash_sales, 245.5);
    assert_eq!((sum.card_sales, sum.transfer_sales), (300.0, 80.0));
    assert_eq!((sum.cash_in, sum.cash_out), (40.0, 60.0));
    assert_eq!(sum.sales_count, 5, "la cancelada no cuenta");

    // Faltante sin explicación: no se puede cerrar
    let err = pos.close_cash(420.0, None).unwrap_err();
    assert!(err.to_string().contains("diferencia"), "{err}");
    assert_eq!(pos.get_cash_session().unwrap().unwrap().status, "open", "sigue abierta");

    // Con observación sí, y la diferencia queda registrada
    let closed = pos.close_cash(420.0, Some("Faltaron 5.50: posible error de cambio".into())).unwrap();
    assert_eq!(closed.expected, 425.5);
    assert_eq!(closed.session.expected_amount, Some(425.5));
    assert_eq!(closed.session.closing_amount, Some(420.0));
    assert_eq!(closed.session.difference, Some(-5.5));
    assert!(pos.get_cash_session().unwrap().is_none());
    let hist = pos.list_cash_sessions(None).unwrap();
    assert_eq!(hist[0].difference, Some(-5.5));
    assert_coherent(pos); // el verificador recalcula el arqueo por su cuenta

    // Sobrante, y cierre exacto (no pide observación)
    pos.open_cash(100.0).unwrap();
    pos.create_sale(sale("b1", &[(p, 20.0, 1.0)], "cash", 20.0)).unwrap();
    let c2 = pos.close_cash(125.0, Some("sobran 5".into())).unwrap();
    assert_eq!((c2.expected, c2.session.difference), (120.0, Some(5.0)));
    pos.open_cash(50.0).unwrap();
    let c3 = pos.close_cash(50.0, None).unwrap();
    assert_eq!(c3.session.difference, Some(0.0));
    assert_coherent(pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 5. Restaurar un respaldo en otra instalación
// ───────────────────────────────────────────────────────────────────────────
fn snapshot(pos: &Pos) -> serde_json::Value {
    let products = serde_json::to_value(pos.list_products(None, true).unwrap()).unwrap();
    let sales: Vec<_> = pos
        .list_sales(None, None, None)
        .unwrap()
        .iter()
        .map(|s| serde_json::to_value(pos.get_sale(s.id).unwrap()).unwrap())
        .collect();
    let sessions = serde_json::to_value(pos.list_cash_sessions(None).unwrap()).unwrap();
    serde_json::json!({ "products": products, "sales": sales, "sessions": sessions })
}

#[test]
fn req5_restaurar_un_respaldo_en_otra_instalacion() {
    // Instalación A: un negocio con historia
    let a = install();
    let cola = product(&a.pos, "Refresco", "COLA", 20.0, 11.0, 30.0);
    let pan = product(&a.pos, "Pan", "PAN", 12.0, 5.0, 15.0);
    a.pos
        .save_customer(CustomerInput { id: None, name: "Cliente Frecuente".into(), phone: Some("555".into()), email: None, address: None })
        .unwrap();
    a.pos.open_cash(300.0).unwrap();
    a.pos.create_sale(sale("h1", &[(cola, 4.0, 20.0), (pan, 2.0, 12.0)], "cash", 200.0)).unwrap();
    a.pos.create_sale(sale("h2", &[(cola, 1.0, 20.0)], "card", 0.0)).unwrap();
    // esperado = 300 de fondo + 104 en efectivo (4×20 + 2×12); la tarjeta no entra al cajón
    a.pos.close_cash(404.0, None).unwrap();
    assert_coherent(&a.pos);
    let snap_a = snapshot(&a.pos);

    let file = a.dir.path().join("respaldo-para-llevar.db");
    a.pos.create_backup(&file).unwrap();
    assert!(file.metadata().unwrap().len() > 0);

    // Después del respaldo A sigue operando: eso NO debe aparecer en la otra instalación
    a.pos.open_cash(0.0).unwrap();
    a.pos.create_sale(sale("h3", &[(cola, 5.0, 20.0)], "card", 0.0)).unwrap();

    // Instalación B: computadora distinta, recién instalada (sin usuarios)
    let b = blank_install();
    assert!(b.pos.needs_setup().unwrap());
    // Un archivo que no es un respaldo de VYRA se rechaza y B queda intacta
    let basura = b.dir.path().join("basura.db");
    std::fs::write(&basura, b"esto no es sqlite").unwrap();
    assert!(b.pos.restore_backup(&basura).is_err());
    let ajena = b.dir.path().join("ajena.db");
    rusqlite::Connection::open(&ajena).unwrap().execute_batch("CREATE TABLE otra_cosa(x)").unwrap();
    assert!(b.pos.restore_backup(&ajena).is_err());
    assert!(b.pos.needs_setup().unwrap(), "un respaldo inválido no debe tocar la instalación");
    assert!(b.pos.restore_backup(&b.dir.path().join("no-existe.db")).is_err());

    b.pos.restore_backup(&file).unwrap();
    assert!(!b.pos.needs_setup().unwrap());
    assert!(b.pos.current_user().is_none(), "tras restaurar hay que iniciar sesión");

    // Las credenciales de A funcionan en B
    b.pos.login(ADMIN.0, ADMIN.1).unwrap();
    assert_eq!(snapshot(&b.pos), snap_a, "B debe ser idéntica a A en el instante del respaldo");
    assert_eq!(stock_of(&b.pos, cola), 25.0);
    assert_eq!(b.pos.list_customers(None).unwrap().len(), 1);
    assert_coherent(&b.pos);
    b.pos.logout().unwrap();
    b.pos.login(ANA.0, ANA.1).unwrap();
    // (las 2 ventas de A las hizo el administrador: la cajera restaurada solo ve las suyas)
    assert_eq!(b.pos.list_sales(None, None, None).unwrap().len(), 0);
    assert_eq!(b.pos.current_user().unwrap().role, Role::Cashier);
    b.pos.logout().unwrap();

    // B funciona normalmente: abre caja y vende, y sigue coherente
    b.pos.login(ADMIN.0, ADMIN.1).unwrap();
    b.pos.open_cash(0.0).unwrap();
    b.pos.create_sale(sale("b-nueva", &[(pan, 1.0, 12.0)], "cash", 12.0)).unwrap();
    assert_coherent(&b.pos);

    // Restaurar sobre una instalación EN USO: exige administrador y guarda copia previa
    let ana_session = b.pos.logout().and_then(|_| b.pos.login(ANA.0, ANA.1));
    ana_session.unwrap();
    expect_forbidden("restaurar siendo cajero", b.pos.restore_backup(&file));
    b.pos.logout().unwrap();
    b.pos.login(ADMIN.0, ADMIN.1).unwrap();
    b.pos.restore_backup(&file).unwrap(); // vuelve al estado del respaldo
    b.pos.login(ADMIN.0, ADMIN.1).unwrap();
    assert_eq!(snapshot(&b.pos), snap_a, "se deshizo la venta posterior al respaldo");
    let safety: Vec<_> = std::fs::read_dir(b.backups())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("pos-before-restore-"))
        .collect();
    assert_eq!(safety.len(), 1, "debe quedar una copia de seguridad previa a la restauración");
}

// ───────────────────────────────────────────────────────────────────────────
// 6. Importar un perfil sin perder los productos existentes
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn req6_importar_un_perfil_no_pierde_ni_pisa_lo_existente() {
    let env = install();
    let pos = &env.pos;
    let cola = product(pos, "Refresco 600ml", "COLA", 20.0, 11.0, 24.0);
    let pan = product(pos, "Pan dulce", "PAN", 12.0, 5.0, 10.0);
    pos.open_cash(0.0).unwrap();
    let venta = pos.create_sale(sale("p1", &[(cola, 8.0, 20.0)], "cash", 200.0)).unwrap();
    assert_eq!(stock_of(pos, cola), 16.0);
    let detalle_antes = serde_json::to_value(pos.get_sale(venta.sale.id).unwrap()).unwrap();

    let perfil = serde_json::json!({
        "version": 1,
        "settings": { "business_name": "Tienda Importada", "default_tax": "8" },
        "categories": ["Bebidas", "Panadería"],
        "products": [
            { "sku": "COLA", "name": "Refresco 600ml NUEVO NOMBRE", "category": "Bebidas",
              "price": 22.0, "cost": 12.0, "stock": 999.0, "minStock": 5.0, "taxRate": 16.0, "trackStock": true },
            { "sku": "GAL", "barcode": "7501000", "name": "Galletas", "category": "Panadería",
              "price": 15.0, "cost": 8.0, "stock": 30.0, "minStock": 3.0, "taxRate": 0.0, "trackStock": true },
            { "name": "Servicio de envío", "price": 50.0, "trackStock": false }
        ],
        "customers": [ { "name": "Ana Pérez", "phone": "555", "email": null, "address": null } ]
    })
    .to_string();

    let r = pos.import_profile(&perfil).unwrap();
    assert_eq!(
        r,
        ImportReport { settings_updated: 2, categories_added: 2, products_added: 2, products_updated: 1, customers_added: 1 }
    );

    let todos = pos.list_products(None, true).unwrap();
    assert_eq!(todos.len(), 4, "2 existentes + 2 nuevos: no se perdió ninguno");
    let get = |sku: &str| todos.iter().find(|p| p.sku.as_deref() == Some(sku)).unwrap();
    assert_eq!(get("PAN").stock, 10.0, "lo que no viene en el perfil queda intacto");
    assert_eq!(get("PAN").price, 12.0);
    assert_eq!(get("COLA").price, 22.0, "el precio sí se actualiza");
    assert_eq!(get("COLA").name, "Refresco 600ml NUEVO NOMBRE");
    assert_eq!(get("COLA").stock, 16.0, "las existencias reales NUNCA se pisan con las del perfil (999)");
    assert_eq!(get("GAL").stock, 30.0, "un producto nuevo entra con las existencias del perfil");
    assert!(todos.iter().any(|p| p.name == "Servicio de envío" && !p.track_stock));
    assert_eq!(pos.get_settings().unwrap()["business_name"], "Tienda Importada");

    // El historial no se tocó
    assert_eq!(serde_json::to_value(pos.get_sale(venta.sale.id).unwrap()).unwrap(), detalle_antes);
    assert_eq!(pos.list_sales(None, None, None).unwrap().len(), 1);
    assert_coherent(pos); // el inventario importado quedó con su movimiento inicial

    // Idempotente: importar dos veces no duplica nada
    let r2 = pos.import_profile(&perfil).unwrap();
    assert_eq!((r2.products_added, r2.customers_added, r2.categories_added), (0, 0, 0));
    assert_eq!(r2.products_updated, 3);
    assert_eq!(pos.list_products(None, true).unwrap().len(), 4);
    assert_eq!(pos.list_customers(None).unwrap().len(), 1);
    assert_eq!(stock_of(pos, cola), 16.0);
    let _ = pan;

    // Atómico: un perfil con un dato inválido al final no importa NADA
    let malo = serde_json::json!({
        "version": 1,
        "products": [
            { "sku": "OK1", "name": "Sí debería entrar", "price": 1.0 },
            { "sku": "MALO", "name": "Precio negativo", "price": -5.0 }
        ]
    })
    .to_string();
    assert!(pos.import_profile(&malo).is_err());
    assert!(pos.import_profile("{ esto no es json").is_err());
    assert!(pos.import_profile(&serde_json::json!({"version": 99}).to_string()).is_err());
    // Conflicto a mitad de importación: el SKU «PAN» identifica al pan existente, pero el código de
    // barras que trae ya pertenece a las galletas -> la base lo rechaza y se revierte TODO el perfil.
    let conflicto = serde_json::json!({
        "version": 1,
        "products": [
            { "sku": "NUEVO-A", "name": "Nuevo A", "price": 1.0 },
            { "sku": "PAN", "barcode": "7501000", "name": "Pan con código ajeno", "price": 99.0 }
        ]
    })
    .to_string();
    assert!(pos.import_profile(&conflicto).is_err());
    assert_eq!(pos.list_products(None, true).unwrap().len(), 4, "los rechazos no dejaron nada a medias");
    assert!(pos.list_products(None, true).unwrap().iter().all(|p| p.sku.as_deref() != Some("NUEVO-A")));
    let pan_ahora = pos.list_products(Some("PAN".into()), true).unwrap().remove(0);
    assert_eq!((pan_ahora.price, pan_ahora.name.as_str()), (12.0, "Pan dulce"), "el conflicto no cambió el pan");

    // Exportar de una instalación e importar en otra (la forma típica de "clonar" el catálogo)
    let json = serde_json::to_string(&pos.export_profile().unwrap()).unwrap();
    let otra = install();
    let r3 = otra.pos.import_profile(&json).unwrap();
    assert_eq!(r3.products_added, 4);
    assert_eq!(stock_of(&otra.pos, otra.pos.list_products(Some("COLA".into()), true).unwrap()[0].id), 16.0);
    assert_coherent(&otra.pos);
    // El perfil no arrastra ventas ni usuarios
    assert_eq!(otra.pos.list_sales(None, None, None).unwrap().len(), 0);
    assert_eq!(otra.pos.list_users().unwrap().len(), 2);

    // Un cajero no puede importar ni exportar
    otra.pos.logout().unwrap();
    otra.login_ana();
    expect_forbidden("importar perfil", otra.pos.import_profile(&json));
    expect_forbidden("exportar perfil", otra.pos.export_profile());
}

// ───────────────────────────────────────────────────────────────────────────
// 7. Impedir que un cajero realice operaciones no autorizadas
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn req7_un_cajero_no_puede_hacer_operaciones_de_administrador() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Producto", "P", 100.0, 40.0, 50.0);
    let cliente = pos
        .save_customer(CustomerInput { id: None, name: "Cliente".into(), phone: None, email: None, address: None })
        .unwrap();
    pos.open_cash(100.0).unwrap();
    let venta_admin = pos.create_sale(sale("adm-1", &[(p, 1.0, 100.0)], "card", 0.0)).unwrap();

    pos.logout().unwrap();
    env.login_ana();
    assert_eq!(pos.current_user().unwrap().role, Role::Cashier);

    // ── Operaciones que SÍ puede hacer
    assert_eq!(pos.list_products(None, false).unwrap().len(), 1);
    assert!(pos.get_cash_session().unwrap().is_some());
    pos.save_customer(CustomerInput { id: None, name: "Nuevo cliente".into(), phone: None, email: None, address: None }).unwrap();
    let mut con_descuento = sale("ana-1", &[(p, 1.0, 100.0)], "cash", 100.0);
    con_descuento.discount = 10.0; // exactamente el 10 % permitido
    assert_eq!(pos.create_sale(con_descuento).unwrap().sale.total, 90.0);
    let mis_ventas = pos.list_sales(None, None, None).unwrap();
    assert_eq!(mis_ventas.len(), 1, "solo ve sus propias ventas");

    // ── Catálogo e inventario
    let nuevo = ProductInput { name: "Colado".into(), price: 1.0, track_stock: true, active: true, ..Default::default() };
    expect_forbidden("crear producto", pos.save_product(nuevo));
    expect_forbidden("editar precio", pos.save_product(ProductInput { id: Some(p), name: "Producto".into(), price: 1.0, track_stock: true, active: true, ..Default::default() }));
    expect_forbidden("desactivar producto", pos.delete_product(p));
    expect_forbidden("crear categoría", pos.save_category("X"));
    expect_forbidden("borrar categoría", pos.delete_category(1));
    expect_forbidden("ajustar inventario", pos.adjust_stock(p, 100.0, "purchase", None));
    expect_forbidden("ver kardex", pos.list_stock_movements(None, None));
    assert_eq!(stock_of(pos, p), 48.0);
    assert_eq!(pos.list_products(None, true).unwrap().len(), 1, "pedir 'inactivos' no le muestra más");

    // ── Ventas: precios, descuentos y cancelaciones
    expect_forbidden("cambiar el precio en la venta", pos.create_sale(sale("ana-2", &[(p, 1.0, 1.0)], "cash", 5.0)));
    let mut linea = sale("ana-3", &[(p, 1.0, 100.0)], "cash", 100.0);
    linea.items[0].discount = 5.0;
    expect_forbidden("descuento por producto", pos.create_sale(linea));
    let mut mucho = sale("ana-4", &[(p, 1.0, 100.0)], "cash", 100.0);
    mucho.discount = 11.0;
    expect_forbidden("descuento mayor al 10 %", pos.create_sale(mucho));
    expect_forbidden("cancelar venta", pos.cancel_sale(mis_ventas[0].id, None));
    expect_forbidden("ver venta ajena", pos.get_sale(venta_admin.sale.id));
    expect_forbidden("imprimir venta ajena", pos.render_ticket(venta_admin.sale.id));
    assert_eq!(stock_of(pos, p), 48.0, "ningún intento rechazado movió inventario");

    // ── Caja: no puede cerrar la caja que abrió otro
    expect_forbidden("cerrar caja ajena", pos.close_cash(100.0, None));
    let abierta = pos.get_cash_session().unwrap().unwrap();
    expect_forbidden("ver arqueo ajeno", pos.cash_summary(abierta.id));
    assert!(pos.list_cash_sessions(None).unwrap().is_empty());

    // ── Administración
    expect_forbidden("listar usuarios", pos.list_users());
    expect_forbidden(
        "crearse un usuario administrador",
        pos.save_user(UserInput { id: None, username: "mallory".into(), display_name: "M".into(), role: Role::Admin, password: Some("password123".into()), active: true }),
    );
    expect_forbidden(
        "ascenderse a administrador",
        pos.save_user(UserInput { id: Some(pos.current_user().unwrap().id), username: "ana".into(), display_name: "Ana".into(), role: Role::Admin, password: None, active: true }),
    );
    let mut ajustes = HashMap::new();
    ajustes.insert("cashier_max_discount_pct".to_string(), "100".to_string());
    expect_forbidden("subir su propio límite de descuento", pos.save_settings(ajustes));
    expect_forbidden("respaldar", pos.create_backup(&env.dir.path().join("x.db")));
    expect_forbidden("restaurar", pos.restore_backup(&env.dir.path().join("x.db")));
    expect_forbidden("exportar perfil", pos.export_profile());
    expect_forbidden("importar perfil", pos.import_profile("{\"version\":1}"));
    expect_forbidden("verificar coherencia", pos.verify_integrity());
    expect_forbidden("ver bitácora", pos.list_audit(None));
    expect_forbidden("ver reportes", pos.get_report(7));
    expect_forbidden("ver tablero", pos.get_dashboard());
    expect_forbidden("borrar cliente", pos.delete_customer(cliente));
    expect_forbidden("repetir configuración inicial", pos.setup_first_admin("otro", "Otro", "password123"));
    assert_eq!(count(&env, "users"), 2);

    // Todo intento rechazado dejó un rastro de venta/inventario nulo y el sistema sigue coherente
    pos.logout().unwrap();
    // ── Sin sesión nadie puede nada
    assert!(matches!(pos.list_products(None, false), Err(Error::Unauthenticated)));
    assert!(matches!(pos.create_sale(sale("x", &[(p, 1.0, 100.0)], "cash", 100.0)), Err(Error::Unauthenticated)));
    assert!(matches!(pos.open_cash(0.0), Err(Error::Unauthenticated)));

    // ── Autenticación
    assert!(pos.login("ana", "mala-contraseña").is_err());
    assert!(pos.login("nadie", "ana-12345").is_err());
    env.login_admin();
    // No se puede dejar al sistema sin administradores
    let me = pos.current_user().unwrap();
    assert!(pos
        .save_user(UserInput { id: Some(me.id), username: me.username.clone(), display_name: me.display_name.clone(), role: Role::Cashier, password: None, active: true })
        .is_err());
    assert!(pos
        .save_user(UserInput { id: Some(me.id), username: me.username, display_name: me.display_name, role: Role::Admin, password: None, active: false })
        .is_err());
    // Contraseña débil rechazada; usuario desactivado no entra
    assert!(pos.save_user(UserInput { id: None, username: "z".into(), display_name: "Z".into(), role: Role::Cashier, password: Some("123".into()), active: true }).is_err());
    let ana = pos.list_users().unwrap().into_iter().find(|u| u.username == "ana").unwrap();
    pos.save_user(UserInput { id: Some(ana.id), username: "ana".into(), display_name: ana.display_name, role: Role::Cashier, password: None, active: false }).unwrap();
    pos.logout().unwrap();
    assert!(pos.login("ana", "ana-12345").is_err(), "un usuario desactivado no puede entrar");
    env.login_admin();
    // Todo queda en la bitácora, incluidos los intentos fallidos de acceso
    let bitacora = pos.list_audit(Some(1000)).unwrap();
    assert!(bitacora.iter().any(|a| a.action == "login.failed"));
    assert!(bitacora.iter().any(|a| a.action == "sale.create"));
    assert_coherent(pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 8. Trabajar sin Internet durante toda una jornada
// ───────────────────────────────────────────────────────────────────────────
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// Si se ejecuta con `POS_REQUIRE_NO_NETWORK=1` (ver `scripts/test-offline.sh`, que usa un
/// namespace de red vacío), comprueba que de verdad no hay red antes de empezar la jornada.
fn assert_no_network_if_required() {
    if std::env::var("POS_REQUIRE_NO_NETWORK").as_deref() != Ok("1") {
        eprintln!("(aviso) sin POS_REQUIRE_NO_NETWORK=1 esta prueba no verifica que la red esté caída; usa scripts/test-offline.sh");
        return;
    }
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;
    for addr in ["1.1.1.1:443", "8.8.8.8:53", "142.250.0.1:443"] {
        let sa: SocketAddr = addr.parse().unwrap();
        assert!(
            TcpStream::connect_timeout(&sa, Duration::from_secs(2)).is_err(),
            "se logró conectar a {addr}: el entorno NO está sin Internet"
        );
    }
}

#[test]
fn req8_una_jornada_completa_sin_internet() {
    assert_no_network_if_required();
    let env = install();
    let pos = &env.pos;

    // Catálogo: 15 productos
    let mut rng = Lcg(42);
    let mut ids = Vec::new();
    let mut price: HashMap<i64, f64> = HashMap::new();
    let mut stock: HashMap<i64, f64> = HashMap::new();
    for i in 0..15 {
        let pr = (5 + i * 5) as f64;
        let id = product(pos, &format!("Producto {i:02}"), &format!("SKU{i:02}"), pr, pr / 2.0, 500.0);
        ids.push(id);
        price.insert(id, pr);
        stock.insert(id, 500.0);
    }

    pos.logout().unwrap();
    env.login_ana();
    let session = pos.open_cash(1000.0).unwrap();
    let mut cash_expected = 1000.0;
    let mut sales_made: Vec<(i64, f64, &'static str, Vec<(i64, f64)>)> = Vec::new();
    let (mut prints_ok, mut prints_failed) = (0, 0);

    for i in 0..200u64 {
        // A media jornada entra el administrador: cancela una venta y repone mercancía
        if i == 100 {
            pos.logout().unwrap();
            env.login_admin();
            let (sid, total, method, lines) = sales_made.remove(10);
            pos.cancel_sale(sid, Some("producto defectuoso".into())).unwrap();
            for (pid, q) in lines {
                *stock.get_mut(&pid).unwrap() += q;
            }
            if method == "cash" {
                cash_expected -= total;
            }
            pos.adjust_stock(ids[0], 50.0, "purchase", Some("llegó el proveedor".into())).unwrap();
            *stock.get_mut(&ids[0]).unwrap() += 50.0;
            pos.logout().unwrap();
            env.login_ana();
        }
        if i == 50 {
            pos.add_cash_movement("in", 100.0, "Cambio extra").unwrap();
            cash_expected += 100.0;
        }
        if i == 150 {
            pos.add_cash_movement("out", 150.0, "Pago de luz").unwrap();
            cash_expected -= 150.0;
        }

        let n_lines = 1 + rng.next(3) as usize;
        let mut lines: Vec<(i64, f64)> = Vec::new();
        while lines.len() < n_lines {
            let pid = ids[rng.next(ids.len() as u64) as usize];
            if lines.iter().all(|(x, _)| *x != pid) {
                lines.push((pid, 1.0 + rng.next(4) as f64));
            }
        }
        let total: f64 = lines.iter().map(|(pid, q)| q * price[pid]).sum();
        let method = ["cash", "card", "transfer"][(i % 3) as usize];
        let paid = if method == "cash" { (total / 50.0).ceil() * 50.0 } else { 0.0 };
        let input = sale(&format!("jornada-{i}"), &lines.iter().map(|(p, q)| (*p, *q, price[p])).collect::<Vec<_>>(), method, paid);
        let s = pos.create_sale(input.clone()).unwrap();
        assert_eq!(s.sale.total, total);
        for (pid, q) in &lines {
            *stock.get_mut(pid).unwrap() -= q;
        }
        if method == "cash" {
            cash_expected += total;
        }
        // De vez en cuando el cajero reintenta el cobro (doble clic): no debe duplicar
        if i % 25 == 0 {
            assert!(pos.create_sale(input).unwrap().replayed);
        }
        // Impresión: algunas fallan (se acabó el papel) y la venta sigue igual
        if i % 10 == 0 {
            let job = pos
                .print_sale(s.sale.id, |_| if (i / 10) % 3 == 1 { Err("sin papel".to_string()) } else { Ok(()) })
                .unwrap();
            if job.status == "ok" { prints_ok += 1 } else { prints_failed += 1 }
        }
        sales_made.push((s.sale.id, total, method, lines));
    }

    // Cierre: el efectivo contado coincide con el esperado calculado de forma independiente
    let sum = pos.cash_summary(session.id).unwrap();
    assert_eq!(sum.expected, cash_expected);
    assert_eq!(sum.sales_count as usize, sales_made.len());
    let closed = pos.close_cash(cash_expected, None).unwrap();
    assert_eq!(closed.session.difference, Some(0.0));

    // Inventario: cada producto coincide con el modelo independiente
    env.pos.logout().unwrap();
    env.login_admin();
    for pid in &ids {
        assert_eq!(stock_of(pos, *pid), stock[pid], "producto #{pid}");
    }
    assert_eq!(count(&env, "sales"), 200);
    assert_eq!(count(&env, "payments"), 200);
    assert!(prints_ok > 0 && prints_failed > 0, "la jornada incluyó impresiones buenas y fallidas");
    assert_eq!(count(&env, "print_jobs"), prints_ok + prints_failed);
    assert_coherent(pos);
    // Y quedó un respaldo automático del cierre de la jornada
    assert_eq!(pos.list_backups().unwrap().len(), 1);
}

#[test]
fn req8b_el_proyecto_no_depende_de_ninguna_red() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));

    // Dependencias de Rust: nada de clientes HTTP, sockets asíncronos ni plugins de red
    let prohibidos = ["reqwest", "hyper", "ureq", "curl", "isahc", "surf", "attohttpc", "tokio", "async-std", "websocket", "tungstenite", "tauri-plugin-http", "tauri-plugin-websocket", "tauri-plugin-updater"];
    for manifest in ["Cargo.toml", "../Cargo.toml"] {
        let text = read(manifest);
        for dep in prohibidos {
            assert!(!text.contains(dep), "{manifest} depende de «{dep}»");
        }
    }
    // Dependencias del frontend: ninguna librería de red
    let pkg = read("../../package.json");
    for dep in ["axios", "swr", "react-query", "@tanstack/react-query", "socket.io", "firebase", "supabase"] {
        assert!(!pkg.contains(dep), "package.json depende de «{dep}»");
    }
    // Código del frontend: ni fetch, ni XHR, ni WebSocket, ni URLs remotas, ni fuentes de CDN
    fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out)
            } else {
                out.push(p)
            }
        }
    }
    let mut files = Vec::new();
    walk(&root.join("../../src"), &mut files);
    files.push(root.join("../../index.html"));
    assert!(files.len() > 5);
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for needle in ["fetch(", "XMLHttpRequest", "WebSocket", "EventSource", "sendBeacon", "http://", "https://", "googleapis", "@import url"] {
            assert!(!text.contains(needle), "{} usa «{needle}»", f.display());
        }
    }
    // La configuración de Tauri solo habla con el servidor de desarrollo local
    let mut conf: serde_json::Value = serde_json::from_str(&read("../tauri.conf.json")).unwrap();
    conf.as_object_mut().unwrap().remove("$schema"); // es solo una referencia para el editor
    let conf = conf.to_string();
    assert!(!conf.contains("https://"), "tauri.conf.json referencia una URL remota");
    assert!(conf.matches("http://").count() == conf.matches("http://localhost").count());
}

// ───────────────────────────────────────────────────────────────────────────
// 9. Los errores de impresión no alteran una venta confirmada
// ───────────────────────────────────────────────────────────────────────────
fn estado(env: &Env, sale_id: i64, product_id: i64, session_id: i64) -> serde_json::Value {
    let pos = &env.pos;
    serde_json::json!({
        "venta": pos.get_sale(sale_id).unwrap(),
        "stock": stock_of(pos, product_id),
        "caja": pos.cash_summary(session_id).unwrap().expected,
        "filas": {
            "sales": count(env, "sales"), "sale_items": count(env, "sale_items"),
            "payments": count(env, "payments"), "stock_movements": count(env, "stock_movements"),
        },
    })
}

#[test]
fn req9_un_error_de_impresion_no_altera_la_venta_confirmada() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Producto", "P", 50.0, 20.0, 10.0);
    let session = pos.open_cash(0.0).unwrap();
    let s = pos.create_sale(sale("imp-1", &[(p, 2.0, 50.0)], "cash", 120.0)).unwrap();
    assert_eq!((s.sale.status.as_str(), s.sale.change_amount), ("completed", 20.0));
    let antes = estado(&env, s.sale.id, p, session.id);

    // La impresora devuelve un error
    let job1 = pos.print_sale(s.sale.id, |_| Err("Impresora sin papel".to_string())).unwrap();
    assert_eq!(job1.status, "error");
    assert_eq!(job1.error.as_deref(), Some("Impresora sin papel"));
    // La impresora se cae con un pánico (driver defectuoso)
    let job2 = pos.print_sale(s.sale.id, |_| panic!("el driver explotó")).unwrap();
    assert_eq!(job2.status, "error");
    // El error de impresión del lado de la interfaz (window.print falló) también se registra
    let job3 = pos.record_print(s.sale.id, Err("Diálogo cancelado".into())).unwrap();
    assert_eq!(job3.status, "error");

    // La venta, el inventario, el pago y la caja son EXACTAMENTE los mismos
    assert_eq!(estado(&env, s.sale.id, p, session.id), antes);
    assert_eq!(pos.get_sale(s.sale.id).unwrap().sale.status, "completed");
    assert_coherent(pos);

    // El ticket que recibió la impresora tiene los datos correctos
    let mut recibido = String::new();
    let job4 = pos
        .print_sale(s.sale.id, |t| {
            recibido = t.to_string();
            Ok(())
        })
        .unwrap();
    assert_eq!(job4.status, "ok");
    assert!(recibido.contains(&s.sale.folio), "{recibido}");
    assert!(recibido.contains("TOTAL") && recibido.contains("100.00"), "{recibido}");
    assert!(recibido.contains("Cambio") && recibido.contains("20.00"), "{recibido}");
    assert_eq!(estado(&env, s.sale.id, p, session.id), antes);

    // Quedó el rastro de los 4 intentos y se puede reintentar cuantas veces haga falta
    let jobs = pos.list_print_jobs(s.sale.id).unwrap();
    assert_eq!(jobs.iter().map(|j| j.status.as_str()).collect::<Vec<_>>(), ["error", "error", "error", "ok"]);
    assert_eq!(count(&env, "print_jobs"), 4);

    // Aun con errores de impresión, la caja se cierra con el arqueo correcto
    let closed = pos.close_cash(100.0, None).unwrap();
    assert_eq!((closed.expected, closed.session.difference), (100.0, Some(0.0)));
    assert_coherent(pos);

    // Imprimir una venta inexistente o ajena no es posible y tampoco crea registros
    assert!(pos.print_sale(9999, |_| Ok(())).is_err());
    assert_eq!(count(&env, "print_jobs"), 4);
}
