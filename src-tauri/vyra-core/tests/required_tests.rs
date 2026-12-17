//! Las 9 pruebas mínimas pedidas, una por una y con el nombre de lo que comprueban.

mod common;
use common::*;
use vyra_core::*;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;

// ───────────────────────────────────────────────────────────────────────────
// 1. Registrar una venta y comprobar que el inventario disminuye correctamente
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn t1_venta_descuenta_inventario_correctamente() {
    let env = install();
    let pos = &env.pos;
    let a = product(pos, "Producto A", 116.0, 60.0, 10.0);
    let b = {
        let id = pos
            .save_product(ProductInput {
                name: "Producto B".into(),
                price: c(50.0),
                cost: c(20.0),
                stock: 5.0,
                tax_rate: 0.0,
                track_stock: true,
                active: true,
                ..Default::default()
            })
            .unwrap();
        id
    };
    let servicio = pos
        .save_product(ProductInput {
            name: "Servicio".into(),
            price: c(200.0),
            tax_rate: 16.0,
            track_stock: false,
            active: true,
            ..Default::default()
        })
        .unwrap();
    pos.open_cash(c(0.0)).unwrap();

    // Misma línea repetida (A dos veces) + otro producto + un servicio sin inventario
    let sale = sell(pos, &[(a, 2.0), (b, 1.0), (a, 1.0), (servicio, 1.0)], "cash", 1000.0);
    approx(sale.sale.total, 3.0 * 116.0 + 50.0 + 200.0);
    assert_eq!(stock_of(pos, a), 7.0, "A: 10 − 3");
    assert_eq!(stock_of(pos, b), 4.0, "B: 5 − 1");
    assert_eq!(stock_of(pos, servicio), 0.0, "un servicio no controla inventario");

    // Kardex: cada unidad vendida deja su rastro ligado a la venta
    let kardex_a: Vec<_> = pos.list_stock_movements(Some(a), None).unwrap();
    let vendidas: f64 = kardex_a.iter().filter(|m| m.kind == "sale").map(|m| m.quantity).sum();
    assert_eq!(vendidas, -3.0);
    assert!(pos.list_stock_movements(Some(servicio), None).unwrap().is_empty());

    // Vender exactamente lo que queda deja el stock en 0 …
    sell(pos, &[(a, 7.0)], "card", 0.0);
    assert_eq!(stock_of(pos, a), 0.0);

    // … y una unidad más se rechaza sin tocar nada
    let ventas_antes = env.count("sales");
    let err = pos.create_sale(sale_input(pos, &[(a, 1.0)], "cash", 500.0)).unwrap_err();
    assert!(err.to_string().contains("insuficientes"), "{err}");
    assert_eq!(stock_of(pos, a), 0.0);
    assert_eq!(env.count("sales"), ventas_antes);

    // Cancelar la primera venta devuelve exactamente lo descontado
    pos.cancel_sale(sale.sale.id, Some("error de captura".into())).unwrap();
    assert_eq!(stock_of(pos, a), 3.0);
    assert_eq!(stock_of(pos, b), 5.0);
    assert!(pos.cancel_sale(sale.sale.id, None).is_err(), "no se puede cancelar dos veces");
    assert_eq!(stock_of(pos, a), 3.0);

    assert_consistent(pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 2. Interrumpir una transacción y comprobar que no queda una venta incompleta
// ───────────────────────────────────────────────────────────────────────────
fn snapshot(env: &Env, pid: i64) -> (i64, i64, i64, i64, i64, f64, i64) {
    let summary = env.pos.cash_summary(env.pos.get_cash_session().unwrap().unwrap().id).unwrap();
    (
        env.count("sales"),
        env.count("sale_items"),
        env.count("payments"),
        env.count("stock_movements"),
        env.raw()
            .query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'sale.create'", [], |r| r.get(0))
            .unwrap(),
        stock_of(&env.pos, pid),
        summary.expected,
    )
}

#[test]
fn t2_transaccion_interrumpida_no_deja_venta_incompleta() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Galletas", 116.0, 60.0, 10.0);
    pos.open_cash(c(500.0)).unwrap();
    let before = snapshot(&env, p);

    let input = sale_input(pos, &[(p, 3.0)], "cash", 400.0);

    // Fallo después de insertar partidas, y después de descontar inventario
    for fault in [Fault::AfterItems, Fault::AfterStock] {
        let r = pos.create_sale_with_fault(input.clone(), fault);
        assert!(r.is_err(), "{fault:?}");
        assert_eq!(snapshot(&env, p), before, "{fault:?} dejó datos a medias");
    }

    // Pánico justo antes del COMMIT (todo ya escrito dentro de la transacción)
    let r = catch_unwind(AssertUnwindSafe(|| pos.create_sale_with_fault(input.clone(), Fault::PanicBeforeCommit)));
    assert!(r.is_err(), "debía entrar en pánico");
    assert_eq!(snapshot(&env, p), before, "el pánico dejó datos a medias");

    // Los intentos fallidos no «queman» la operación ni el folio: se puede reintentar con el MISMO token
    let ok = pos.create_sale(input.clone()).unwrap();
    assert!(!ok.replayed);
    assert_eq!(ok.sale.folio, "V-000001");
    assert_eq!(stock_of(pos, p), 7.0);
    assert_eq!(env.count("sales"), 1);
    assert_consistent(pos);
}

/// Hijo de la prueba anterior: realiza una venta y MUERE (abort, sin desenrollar la pila ni
/// cerrar la base) justo antes del COMMIT. Solo actúa si el padre le pasa la carpeta.
#[test]
fn crash_child() {
    let Ok(dir) = std::env::var("POS_CRASH_DIR") else { return };
    let pos = open_in(Path::new(&dir));
    admin(&pos);
    let p = pos.list_products(None, false).unwrap()[0].id;
    let input = sale_input(&pos, &[(p, 2.0)], "cash", 500.0);
    let _ = pos.create_sale_with_fault(input, Fault::AbortBeforeCommit);
    unreachable!("el proceso debió morir antes del COMMIT");
}

#[test]
fn t2b_muerte_del_proceso_a_media_venta() {
    let env = install();
    let p = product(&env.pos, "Agua", 116.0, 60.0, 10.0);
    env.pos.open_cash(c(500.0)).unwrap();
    let dir = env.dir.path().to_path_buf();
    let env = {
        // Cierra la conexión del padre para que el hijo sea el único dueño de la base.
        let Env { dir: d, pos } = env;
        drop(pos);
        Env { dir: d, pos: open_in(&dir) } // reabre después, en el padre, tras la muerte del hijo
    };
    drop(env.pos);

    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["crash_child", "--exact", "--nocapture", "--test-threads=1"])
        .env("POS_CRASH_DIR", &dir)
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(!status.success(), "el hijo debía morir abruptamente");
    // Debe ser la muerte súbita (SIGABRT = 6) justo antes del COMMIT, no un error cualquiera.
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.signal(), Some(6), "el hijo debía morir por abort(), no por otra causa: {status:?}");
    }

    // «Reinicio»: se abre la base con lo que dejó el proceso muerto (WAL sin COMMIT incluido)
    let pos = open_in(&dir);
    admin(&pos);
    assert_eq!(pos.list_sales(None, None, None).unwrap().len(), 0, "no debe existir ninguna venta");
    assert_eq!(stock_of(&pos, p), 10.0, "el inventario no debe haberse descontado");
    let conn = rusqlite::Connection::open(dir.join("pos.db")).unwrap();
    for t in ["sale_items", "payments"] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0, "{t} no debe tener filas huérfanas");
    }
    // La caja sigue abierta y la aplicación puede continuar trabajando normalmente
    assert!(pos.get_cash_session().unwrap().is_some());
    let ok = sell(&pos, &[(p, 1.0)], "cash", 200.0);
    assert_eq!(ok.sale.folio, "V-000001");
    assert_consistent(&pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 3. Intentar cobrar dos veces la misma operación y evitar duplicados
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn t3_cobrar_dos_veces_la_misma_operacion_no_duplica() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Pan", 116.0, 60.0, 10.0);
    let session = pos.open_cash(c(100.0)).unwrap();

    let input = sale_input(pos, &[(p, 2.0)], "cash", 300.0);
    let first = pos.create_sale(input.clone()).unwrap();
    assert!(!first.replayed);

    // Doble clic / reintento tras un timeout: mismo token
    let second = pos.create_sale(input.clone()).unwrap();
    assert!(second.replayed, "debe reconocerse como reintento");
    assert_eq!(second.sale.id, first.sale.id);
    assert_eq!(second.sale.folio, first.sale.folio);

    assert_eq!(env.count("sales"), 1);
    assert_eq!(env.count("payments"), 1);
    assert_eq!(stock_of(pos, p), 8.0, "el inventario baja una sola vez");
    approx(pos.cash_summary(session.id).unwrap().expected, 100.0 + 232.0);

    // Aunque ya no alcance el inventario, reenviar la misma operación devuelve la venta original
    sell(pos, &[(p, 8.0)], "card", 0.0);
    let again = pos.create_sale(input.clone()).unwrap();
    assert!(again.replayed);

    // Concurrencia: 8 hilos cobran la misma operación a la vez → una sola venta
    let shared = Arc::new(env);
    let input = sale_input(&shared.pos, &[(p, 0.0 + 0.0 + 0.0)], "cash", 0.0); // placeholder, se reemplaza abajo
    drop(input);
    shared.pos.save_product(ProductInput {
        id: Some(p),
        sku: Some("PAN".into()),
        name: "Pan".into(),
        price: c(116.0),
        cost: c(60.0),
        min_stock: 1.0,
        tax_rate: 16.0,
        track_stock: true,
        active: true,
        ..Default::default()
    })
    .unwrap();
    shared.pos.adjust_stock(p, 20.0, "purchase", None).unwrap();
    let concurrent = sale_input(&shared.pos, &[(p, 1.0)], "cash", 200.0);
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let env = Arc::clone(&shared);
            let input = concurrent.clone();
            std::thread::spawn(move || env.pos.create_sale(input).unwrap())
        })
        .collect();
    let results: Vec<SaleDetail> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| !r.replayed).count(), 1, "solo uno crea la venta");
    assert_eq!(results.iter().filter(|r| r.replayed).count(), 7);
    assert!(results.iter().all(|r| r.sale.id == results[0].sale.id));
    assert_eq!(shared.count("sales"), 3, "2 anteriores + 1 concurrente");
    assert_eq!(stock_of(&shared.pos, p), 19.0);

    // Un token vacío no está permitido (sin él no habría protección)
    let mut sin_token = sale_input(&shared.pos, &[(p, 1.0)], "cash", 200.0);
    sin_token.client_token = "  ".into();
    assert!(shared.pos.create_sale(sin_token).is_err());

    // Una venta DISTINTA con el mismo contenido sí es otra operación (otro token)
    sell(&shared.pos, &[(p, 1.0)], "cash", 200.0);
    assert_eq!(shared.count("sales"), 4);
    assert_consistent(&shared.pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 4. Cerrar una caja y comprobar el arqueo
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn t4_cierre_de_caja_y_arqueo() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Jugo", 116.0, 60.0, 50.0);
    let session = pos.open_cash(c(1000.0)).unwrap();

    let v1 = sell(pos, &[(p, 2.0)], "cash", 300.0); // +232 efectivo
    let v2 = sell(pos, &[(p, 1.0)], "cash", 116.0); // +116 efectivo (se cancelará)
    sell(pos, &[(p, 1.0)], "card", 0.0); // tarjeta: no entra al efectivo
    sell(pos, &[(p, 3.0)], "transfer", 0.0); // transferencia: no entra al efectivo
    pos.add_cash_movement("in", c(200.0), "Cambio extra del banco").unwrap();
    pos.add_cash_movement("out", c(150.0), "Pago a proveedor de hielo").unwrap();
    pos.cancel_sale(v2.sale.id, Some("cliente se arrepintió".into())).unwrap();
    assert!(pos.add_cash_movement("out", c(99999.0), "imposible").is_err(), "no se puede retirar más de lo que hay");

    let expected = 1000.0 + 232.0 + 200.0 - 150.0; // = 1282
    let s = pos.cash_summary(session.id).unwrap();
    approx(s.cash_sales, 232.0);
    approx(s.card_sales, 116.0);
    approx(s.transfer_sales, 348.0);
    approx(s.cash_in, 200.0);
    approx(s.cash_out, 150.0);
    approx(s.expected, expected);
    assert_eq!(s.sales_count, 3, "la venta cancelada no cuenta");

    // Con una diferencia, el cierre exige observación y la caja sigue abierta
    let err = pos.close_cash(c(expected - 20.0), None).unwrap_err();
    assert!(err.to_string().contains("diferencia"), "{err}");
    assert!(pos.get_cash_session().unwrap().is_some());

    // Con observación: se guarda esperado, contado y diferencia
    let closed = pos.close_cash(c(expected - 20.0), Some("faltan 20, billete roto".into())).unwrap();
    assert_eq!(closed.session.status, "closed");
    approx(closed.session.expected_amount.unwrap(), expected);
    approx(closed.session.closing_amount.unwrap(), expected - 20.0);
    approx(closed.session.difference.unwrap(), -20.0);

    // Caja cerrada: ni ventas, ni movimientos, ni segundo cierre, ni cancelaciones
    assert!(pos.create_sale(sale_input(pos, &[(p, 1.0)], "cash", 200.0)).is_err());
    assert!(pos.add_cash_movement("in", c(1.0), "x").is_err());
    assert!(pos.close_cash(c(0.0), None).is_err());
    assert!(pos.cancel_sale(v1.sale.id, None).is_err(), "no se modifica una caja ya cerrada");
    approx(pos.cash_summary(session.id).unwrap().expected, expected);

    // El cierre dejó un respaldo automático verificable
    let backups = pos.list_backups().unwrap();
    assert!(backups.iter().any(|b| b.name.starts_with("pos-auto-")), "{backups:?}");

    // Otra jornada: cuadre perfecto sin observación
    pos.open_cash(c(300.0)).unwrap();
    sell(pos, &[(p, 1.0)], "cash", 116.0);
    let c2 = pos.close_cash(c(416.0), None).unwrap();
    approx(c2.session.difference.unwrap(), 0.0);

    assert_consistent(pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 5. Restaurar un respaldo en otra instalación
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn t5_restaurar_respaldo_en_otra_instalacion() {
    // Instalación A con historia
    let a = install();
    let pa = &a.pos;
    let p1 = product(pa, "Café", 116.0, 50.0, 40.0);
    let p2 = product(pa, "Pastel", 58.0, 20.0, 15.0);
    pa.save_customer(CustomerInput { id: None, name: "Cliente Frecuente".into(), phone: Some("555".into()), email: None, address: None })
        .unwrap();
    let s1 = pa.open_cash(c(500.0)).unwrap();
    sell(pa, &[(p1, 3.0), (p2, 2.0)], "cash", 600.0);
    sell(pa, &[(p1, 1.0)], "card", 0.0);
    pa.close_cash(c(500.0 + 3.0 * 116.0 + 2.0 * 58.0), None).unwrap();
    pa.open_cash(c(200.0)).unwrap(); // caja abierta al respaldar
    sell(pa, &[(p2, 1.0)], "cash", 100.0);
    let backup = a.dir.path().join("mi-respaldo.db");
    pa.create_backup(&backup).unwrap();
    assert!(backup.exists());
    assert!(!a.dir.path().join("mi-respaldo.db-wal").exists(), "el respaldo es un solo archivo");

    // Instalación B: otra carpeta, completamente nueva
    let dir_b = tempfile::TempDir::new().unwrap();
    let pb = open_in(dir_b.path());
    assert!(pb.needs_setup().unwrap(), "B está vacía");
    pb.restore_backup(&backup).unwrap(); // sin sesión: permitido solo en instalación nueva
    assert!(!pb.needs_setup().unwrap());
    assert!(pb.current_user().is_none(), "tras restaurar hay que iniciar sesión");

    // Con las credenciales de A, B tiene exactamente los mismos datos
    admin(&pb);
    let json = |v: &dyn erased::Ser| v.to_json();
    assert_eq!(json(&pa.list_products(None, true).unwrap()), json(&pb.list_products(None, true).unwrap()));
    assert_eq!(json(&pa.list_sales(None, None, None).unwrap()), json(&pb.list_sales(None, None, None).unwrap()));
    assert_eq!(json(&pa.list_customers(None).unwrap()), json(&pb.list_customers(None).unwrap()));
    assert_eq!(pb.list_cash_sessions(None).unwrap().len(), 2);
    assert_eq!(pb.cash_summary(s1.id).unwrap().expected, pa.cash_summary(s1.id).unwrap().expected);
    cashier(&pb); // los demás usuarios también viajan
    admin(&pb);
    assert_consistent(&pb);

    // B sigue operando (la caja abierta en el respaldo continúa) sin afectar a A
    let antes_a = stock_of(pa, p2);
    sell(&pb, &[(p2, 1.0)], "cash", 100.0);
    assert_eq!(stock_of(&pb, p2), antes_a - 1.0);
    assert_eq!(stock_of(pa, p2), antes_a);
    assert_consistent(&pb);

    // Un archivo basura y una base ajena se rechazan SIN tocar los datos de B
    let basura = dir_b.path().join("basura.db");
    std::fs::write(&basura, b"esto no es sqlite, solo texto").unwrap();
    assert!(pb.restore_backup(&basura).is_err());
    let ajena = dir_b.path().join("ajena.db");
    rusqlite::Connection::open(&ajena).unwrap().execute_batch("CREATE TABLE otra(a);").unwrap();
    let e = pb.restore_backup(&ajena).unwrap_err();
    assert!(e.to_string().contains("falta la tabla"), "{e}");
    admin(&pb);
    assert_eq!(stock_of(&pb, p2), antes_a - 1.0, "los datos de B siguen intactos");
    assert!(pb.restore_backup(Path::new("/no/existe.db")).is_err());

    // Un cajero no puede restaurar en una instalación que ya tiene datos
    cashier(&pb);
    denied!(pb.restore_backup(&backup), "restaurar como cajero");

    // Un administrador sí: reemplaza todo y conserva una copia de lo anterior
    admin(&pb);
    pb.save_product(ProductInput { name: "Solo en B".into(), price: c(1.0), track_stock: false, active: true, ..Default::default() }).unwrap();
    pb.restore_backup(&backup).unwrap();
    admin(&pb);
    assert!(pb.list_products(None, true).unwrap().iter().all(|p| p.name != "Solo en B"), "el respaldo reemplaza los datos");
    let previa = std::fs::read_dir(dir_b.path().join("backups"))
        .unwrap()
        .flatten()
        .find(|f| f.file_name().to_string_lossy().starts_with("pos-prerestore-"))
        .expect("debe quedar una copia previa a la restauración");
    let conn = rusqlite::Connection::open_with_flags(previa.path(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM products WHERE name='Solo en B'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1, "la copia previa conserva lo que había antes de restaurar");
    assert_consistent(&pb);
}

/// Pequeño ayudante para comparar estructuras serializables sin importar su tipo.
mod erased {
    pub trait Ser {
        fn to_json(&self) -> String;
    }
    impl<T: serde::Serialize> Ser for T {
        fn to_json(&self) -> String {
            serde_json::to_string(self).unwrap()
        }
    }
}

// ───────────────────────────────────────────────────────────────────────────
// 6. Importar un perfil sin perder los productos existentes
// ───────────────────────────────────────────────────────────────────────────
fn pp(sku: Option<&str>, barcode: Option<&str>, name: &str, price: f64, stock: f64) -> ProfileProduct {
    ProfileProduct {
        sku: sku.map(Into::into),
        barcode: barcode.map(Into::into),
        name: name.into(),
        category: Some("Importada".into()),
        price: c(price),
        cost: c(1.0),
        stock,
        min_stock: 2.0,
        tax_rate: 16.0,
        track_stock: true,
        sale_unit: "pz".into(),
        wholesale_price: 0,
    }
}

fn profile(products: Vec<ProfileProduct>) -> String {
    serde_json::to_string(&Profile {
        version: 2,
        settings: HashMap::from([("business_name".to_string(), "Tienda Importada".to_string())]),
        categories: vec!["Nueva".into()],
        products,
        customers: vec![
            ProfileCustomer { name: "María".into(), phone: Some("111".into()), email: None, address: None },
            ProfileCustomer { name: "Luis".into(), phone: None, email: Some("l@x.com".into()), address: None },
        ],
    })
    .unwrap()
}

#[test]
fn t6_importar_perfil_sin_perder_productos_existentes() {
    let env = install();
    let pos = &env.pos;
    let p1 = product(pos, "P1", 100.0, 40.0, 10.0);
    let p2 = pos
        .save_product(ProductInput {
            sku: Some("P2".into()),
            barcode: Some("7501".into()),
            name: "Producto 2".into(),
            price: c(20.0),
            cost: c(5.0),
            stock: 5.0,
            tax_rate: 16.0,
            track_stock: true,
            active: true,
            ..Default::default()
        })
        .unwrap();
    pos.open_cash(c(0.0)).unwrap();
    sell(pos, &[(p1, 2.0)], "cash", 200.0); // P1 → 8
    let antes: Vec<Product> = pos.list_products(None, true).unwrap();
    let ventas_antes = serde_json::to_string(&pos.list_sales(None, None, None).unwrap()).unwrap();

    let json = profile(vec![
        pp(Some("P1"), None, "P1 renombrado", 150.0, 999.0),      // existe (SKU): NO pisa stock
        pp(None, Some("7501"), "Producto 2 nuevo nombre", 25.0, 888.0), // existe (código de barras)
        pp(Some("P3"), None, "Producto 3", 30.0, 7.0),             // nuevo
        pp(None, None, "Sin código", 12.0, 4.0),                   // nuevo, se identifica por nombre
    ]);
    let r = pos.import_profile(&json).unwrap();
    assert_eq!(r.products_added, 2);
    assert_eq!(r.products_updated, 2);
    assert_eq!(r.customers_added, 2);
    assert!(r.categories_added >= 2);

    let despues = pos.list_products(None, true).unwrap();
    assert_eq!(despues.len(), antes.len() + 2, "se agregaron 2, no se perdió ninguno");
    for old in &antes {
        assert!(despues.iter().any(|p| p.id == old.id), "se perdió «{}»", old.name);
    }
    let n1 = find(pos, p1);
    assert_eq!(n1.name, "P1 renombrado");
    approx(n1.price, 150.0);
    assert_eq!(n1.stock, 8.0, "las existencias reales NO se pisan con el perfil");
    let n2 = find(pos, p2);
    approx(n2.price, 25.0);
    assert_eq!(n2.stock, 5.0);
    assert_eq!(n2.sku.as_deref(), Some("P2"), "conserva su SKU");
    let p3 = despues.iter().find(|p| p.sku.as_deref() == Some("P3")).unwrap();
    assert_eq!(p3.stock, 7.0);
    assert_eq!(pos.list_stock_movements(Some(p3.id), None).unwrap().len(), 1, "stock inicial en el kardex");
    assert_eq!(pos.get_settings().unwrap()["business_name"], "Tienda Importada");

    // El historial de ventas no cambió
    assert_eq!(ventas_antes, serde_json::to_string(&pos.list_sales(None, None, None).unwrap()).unwrap());

    // Importar de nuevo es idempotente: no duplica nada
    let r2 = pos.import_profile(&json).unwrap();
    assert_eq!((r2.products_added, r2.customers_added, r2.categories_added), (0, 0, 0));
    assert_eq!(pos.list_products(None, true).unwrap().len(), despues.len());
    assert_eq!(pos.list_customers(None).unwrap().len(), 2);

    // Todo o nada: un producto inválido al final cancela TODA la importación
    let productos = pos.list_products(None, true).unwrap().len();
    let malo = profile(vec![pp(Some("ZZ"), None, "Válido", 10.0, 1.0), pp(Some("YY"), None, "Inválido", -5.0, 1.0)]);
    assert!(pos.import_profile(&malo).is_err());
    assert_eq!(pos.list_products(None, true).unwrap().len(), productos);

    // Todo o nada también ante un conflicto detectado a media importación (SKU de uno + código de otro)
    let conflicto = profile(vec![pp(Some("ZZ2"), None, "Se debe revertir", 10.0, 1.0), pp(Some("P1"), Some("7501"), "Conflicto", 1.0, 0.0)]);
    assert!(pos.import_profile(&conflicto).is_err());
    assert!(pos.list_products(None, true).unwrap().iter().all(|p| p.sku.as_deref() != Some("ZZ2")));
    assert_eq!(pos.list_products(None, true).unwrap().len(), productos);

    // Versión desconocida y JSON roto
    assert!(pos.import_profile(r#"{"version": 99}"#).is_err());
    assert!(pos.import_profile("no es json").is_err());
    assert_consistent(pos);

    // Exportar de A e importar en una instalación NUEVA recrea el catálogo
    let exportado = serde_json::to_string(&pos.export_profile().unwrap()).unwrap();
    assert!(!exportado.contains("password"), "el perfil no lleva contraseñas");
    let dir_b = tempfile::TempDir::new().unwrap();
    let pb = open_in(dir_b.path());
    pb.setup_first_admin("dueño", "Dueño", "contraseña-larga").unwrap();
    let rb = pb.import_profile(&exportado).unwrap();
    assert_eq!(rb.products_added as usize, pos.list_products(None, false).unwrap().len());
    let skus = |pos: &Pos| {
        let mut v: Vec<_> = pos.list_products(None, false).unwrap().into_iter().map(|p| (p.name, p.price, p.stock.to_bits())).collect();
        v.sort();
        v
    };
    assert_eq!(skus(pos), skus(&pb));
    assert_consistent(&pb);
}

// ───────────────────────────────────────────────────────────────────────────
// 7. Impedir que un cajero realice operaciones no autorizadas
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn t7_cajero_no_puede_realizar_operaciones_no_autorizadas() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Producto", 100.0, 40.0, 20.0);
    let sku = pos.list_products(None, false).unwrap()[0].sku.clone();
    pos.open_cash(c(500.0)).unwrap();
    let venta_admin = sell(pos, &[(p, 1.0)], "cash", 100.0);
    let sesion_admin = pos.get_cash_session().unwrap().unwrap();
    let respaldo = env.dir.path().join("r.db");
    pos.create_backup(&respaldo).unwrap();
    let cliente = pos.save_customer(CustomerInput { id: None, name: "C".into(), phone: None, email: None, address: None }).unwrap();

    let ana = cashier(pos);

    // Administración
    denied!(pos.save_product(ProductInput { name: "Nuevo".into(), price: c(1.0), active: true, ..Default::default() }), "crear producto");
    denied!(pos.save_product(ProductInput { id: Some(p), sku: sku.clone(), name: "Hackeado".into(), price: c(0.01), active: true, track_stock: true, tax_rate: 16.0, ..Default::default() }), "editar producto");
    denied!(pos.delete_product(p), "desactivar producto");
    denied!(pos.save_category("X"), "crear categoría");
    denied!(pos.delete_category(1), "borrar categoría");
    denied!(pos.adjust_stock(p, 100.0, "purchase", None), "ajustar inventario");
    denied!(pos.list_stock_movements(None, None), "ver kardex");
    denied!(pos.cancel_sale(venta_admin.sale.id, None), "cancelar venta");
    denied!(pos.delete_customer(cliente), "borrar cliente");
    denied!(pos.list_users(), "listar usuarios");
    denied!(
        pos.save_user(UserInput { id: Some(ana.id), username: "ana".into(), display_name: "Ana".into(), role: Role::Admin, password: None, active: true }),
        "auto-ascenderse a administrador"
    );
    denied!(
        pos.save_user(UserInput { id: None, username: "otro".into(), display_name: "Otro".into(), role: Role::Admin, password: Some("12345678".into()), active: true }),
        "crear usuario"
    );
    denied!(pos.save_settings(HashMap::from([("cashier_max_discount_pct".to_string(), "100".to_string())])), "cambiar ajustes");
    denied!(pos.get_report(7), "reportes");
    denied!(pos.get_dashboard(), "panel de ventas");
    denied!(pos.list_audit(None), "bitácora");
    denied!(pos.verify_integrity(), "verificación");
    denied!(pos.create_backup(&env.dir.path().join("x.db")), "crear respaldo");
    denied!(pos.list_backups(), "listar respaldos");
    denied!(pos.restore_backup(&respaldo), "restaurar respaldo");
    denied!(pos.export_profile(), "exportar perfil");
    denied!(pos.import_profile(&profile(vec![])), "importar perfil");

    // Caja y ventas ajenas
    denied!(pos.close_cash(c(500.0), None), "cerrar la caja abierta por otro");
    denied!(pos.cash_summary(sesion_admin.id), "ver arqueo de otro");
    denied!(pos.get_sale(venta_admin.sale.id), "ver venta de otro");
    denied!(pos.render_ticket(venta_admin.sale.id), "imprimir venta de otro");
    assert!(pos.list_sales(None, None, None).unwrap().is_empty(), "el historial del cajero solo muestra lo suyo");

    // Precios y descuentos
    let mut input = sale_input(pos, &[(p, 1.0)], "cash", 100.0);
    input.items[0].unit_price = c(1.0);
    denied!(pos.create_sale(input), "cambiar precio");
    let mut input = sale_input(pos, &[(p, 1.0)], "cash", 100.0);
    input.items[0].discount = c(5.0);
    denied!(pos.create_sale(input), "descuento por producto");
    let mut input = sale_input(pos, &[(p, 1.0)], "cash", 100.0);
    input.discount = c(10.5); // el límite configurado es 10 %
    denied!(pos.create_sale(input), "descuento mayor al permitido");

    // Nada de lo anterior dejó rastro
    assert_eq!(env.count("sales"), 1);
    assert_eq!(stock_of(pos, p), 19.0);
    assert_eq!(pos.list_products(None, true).unwrap().len(), 1, "un cajero ni siquiera ve inactivos");

    // Lo permitido SÍ funciona
    let mut ok = sale_input(pos, &[(p, 1.0)], "cash", 100.0);
    ok.discount = c(10.0); // justo el 10 %
    let v = pos.create_sale(ok).unwrap();
    approx(v.sale.total, 90.0);
    assert!(pos.get_sale(v.sale.id).is_ok());
    assert!(pos.save_customer(CustomerInput { id: None, name: "Nuevo cliente".into(), phone: None, email: None, address: None }).is_ok());
    assert!(pos.change_password(CASHIER_PW, "nueva-clave-123").is_ok());
    assert!(pos.login(CASHIER_USER, "nueva-clave-123").is_ok());

    // Sin sesión no se puede nada
    pos.logout().unwrap();
    for (what, r) in [
        ("vender", pos.create_sale(sale_input(&env.pos, &[], "cash", 0.0)).map(|_| ())),
        ("abrir caja", pos.open_cash(c(1.0)).map(|_| ())),
        ("ver productos", pos.list_products(None, false).map(|_| ())),
        ("ver ajustes", pos.get_settings().map(|_| ())),
    ] {
        assert!(matches!(r, Err(Error::Unauthenticated)), "{what}: {r:?}");
    }

    // Cuentas: contraseña incorrecta, usuario desactivado, último administrador
    assert!(pos.login(ADMIN_USER, "incorrecta").is_err());
    admin(pos);
    let lista = pos.list_users().unwrap();
    let ana_id = lista.iter().find(|u| u.username == CASHIER_USER).unwrap().id;
    let admin_id = lista.iter().find(|u| u.username == ADMIN_USER).unwrap().id;
    let e = pos
        .save_user(UserInput { id: Some(admin_id), username: ADMIN_USER.into(), display_name: "Admin".into(), role: Role::Cashier, password: None, active: true })
        .unwrap_err();
    assert!(e.to_string().contains("al menos un administrador"), "{e}");
    pos.save_user(UserInput { id: Some(ana_id), username: CASHIER_USER.into(), display_name: "Ana".into(), role: Role::Cashier, password: None, active: false }).unwrap();
    pos.logout().unwrap();
    assert!(pos.login(CASHIER_USER, "nueva-clave-123").is_err(), "usuario desactivado");
    admin(pos);
    assert!(pos.list_audit(None).unwrap().iter().any(|a| a.action == "login.failed"), "los intentos fallidos quedan en la bitácora");
    assert_consistent(pos);
}

// ───────────────────────────────────────────────────────────────────────────
// 8. Trabajar sin Internet durante toda una jornada
// ───────────────────────────────────────────────────────────────────────────
struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

#[test]
fn t8_jornada_completa_sin_internet() {
    let env = install();
    let pos = &env.pos;
    let mut rng = Rng(42);

    // Catálogo: 12 productos (algunos sin impuesto) + 1 servicio
    let mut precios: HashMap<i64, i64> = HashMap::new();
    let mut stock: HashMap<i64, f64> = HashMap::new();
    let mut ids = Vec::new();
    for i in 0..12 {
        let price = 20.0 + (i as f64) * 13.0;
        let id = product(pos, &format!("Producto {i:02}"), price, price / 2.0, 200.0);
        precios.insert(id, c(price));
        stock.insert(id, 200.0);
        ids.push(id);
    }
    pos.open_cash(c(800.0)).unwrap();

    let (mut cash, mut card, mut transfer, mut cash_in, mut cash_out) = (0i64, 0i64, 0i64, 0i64, 0i64);
    let (mut ventas, mut cancel, mut impresiones, mut ids_ventas) = (0, 0, 0, Vec::new());

    for n in 0..150u32 {
        // Cambio de turno: alternan cajero y administrador
        if n % 25 == 0 {
            pos.logout().unwrap();
            if (n / 25) % 2 == 0 { admin(pos) } else { cashier(pos) };
        }
        let lineas = 1 + rng.next(3) as usize;
        let mut items = Vec::new();
        let mut total_esperado = 0i64;
        for _ in 0..lineas {
            let id = ids[rng.next(ids.len() as u64) as usize];
            let q = (1 + rng.next(3)) as f64;
            items.push((id, q));
            total_esperado += precios[&id] * q as i64;
        }
        let metodo = ["cash", "card", "transfer"][rng.next(3) as usize];
        let pagado = if metodo == "cash" { total_esperado + c(rng.next(50) as f64) } else { 0 };
        let v = sell_cents(pos, &items, metodo, pagado);
        assert_eq!(v.sale.total, total_esperado); // el total se calcula de forma independiente aquí
        for (id, q) in &items {
            *stock.get_mut(id).unwrap() -= q;
        }
        match metodo {
            "cash" => cash += v.sale.total,
            "card" => card += v.sale.total,
            _ => transfer += v.sale.total,
        }
        ventas += 1;
        ids_ventas.push((v.sale.id, items, metodo, v.sale.total));

        // Impresión: cada 7.ª falla (sin papel) y no debe afectar nada
        impresiones += 1;
        if n % 7 == 0 {
            pos.print_sale(v.sale.id, |_| Err("sin papel".into())).unwrap();
        } else {
            pos.print_sale(v.sale.id, |t| if t.contains(&v.sale.folio) { Ok(()) } else { Err("ticket incompleto".into()) }).unwrap();
        }

        // A media jornada: entradas, retiros, resurtido y una cancelación (turnos de administrador)
        if n == 60 {
            pos.logout().unwrap();
            admin(pos);
            pos.add_cash_movement("in", c(100.0), "Cambio extra").unwrap();
            cash_in += c(100.0);
            pos.add_cash_movement("out", c(250.0), "Pago a proveedor").unwrap();
            cash_out += c(250.0);
            pos.adjust_stock(ids[3], 50.0, "purchase", Some("resurtido".into())).unwrap();
            *stock.get_mut(&ids[3]).unwrap() += 50.0;
            let (sid, items, metodo, total) = ids_ventas[10].clone();
            pos.cancel_sale(sid, Some("devolución".into())).unwrap();
            for (id, q) in &items {
                *stock.get_mut(id).unwrap() += q;
            }
            match metodo {
                "cash" => cash -= total,
                "card" => card -= total,
                _ => transfer -= total,
            }
            cancel += 1;
        }
    }
    pos.logout().unwrap();
    admin(pos);

    // Cierre: el arqueo cuadra con lo calculado de forma independiente
    let sesion = pos.get_cash_session().unwrap().unwrap();
    let s = pos.cash_summary(sesion.id).unwrap();
    assert_eq!(s.cash_sales, cash);
    assert_eq!(s.card_sales, card);
    assert_eq!(s.transfer_sales, transfer);
    assert_eq!(s.sales_count, ventas - cancel);
    let esperado = c(800.0) + cash + cash_in - cash_out;
    assert_eq!(s.expected, esperado);
    let cerrada = pos.close_cash(esperado, None).unwrap();
    approx(cerrada.session.difference.unwrap(), 0.0);
    assert_consistent(pos);

    // Reportes consistentes con lo vendido
    let rep = pos.get_report(1).unwrap();
    assert_eq!(rep.totals.total, cash + card + transfer);
    assert_eq!(rep.totals.count, ventas - cancel);

    // «Se apaga la computadora»: se cierra y reabre la base; todo sigue ahí
    let dir = env.dir.path().to_path_buf();
    let Env { dir: tmp, pos } = env;
    drop(pos);
    let pos = open_in(&dir);
    admin(&pos);
    for (id, esperada) in &stock {
        assert_eq!(stock_of(&pos, *id), *esperada, "producto {id}");
    }
    assert_eq!(pos.list_sales(None, None, Some(1000)).unwrap().len() as i64, ventas);
    let conn = rusqlite::Connection::open(dir.join("pos.db")).unwrap();
    let jobs: i32 = conn.query_row("SELECT COUNT(*) FROM print_jobs", [], |r| r.get(0)).unwrap();
    assert_eq!(jobs, impresiones);
    let fallidos: i32 = conn.query_row("SELECT COUNT(*) FROM print_jobs WHERE status='error'", [], |r| r.get(0)).unwrap();
    assert_eq!(fallidos, (0..150).filter(|n| n % 7 == 0).count() as i32);
    assert_consistent(&pos);
    drop(tmp);
}

/// Prueba estática complementaria: el código no depende de ninguna librería de red ni hace
/// peticiones. (La prueba anterior se ejecuta además dentro de un espacio de red vacío:
/// `unshare -rn cargo test t8`.)
#[test]
fn t8b_el_proyecto_no_usa_la_red() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let leer = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();

    let cargo_core = leer("src-tauri/vyra-core/Cargo.toml");
    let cargo_app = leer("src-tauri/Cargo.toml");
    // Único acceso a red permitido: el plugin de actualizaciones de la propia app,
    // que en tiempo de ejecución está apagado salvo que el administrador lo active
    // (las pruebas de negocio siguen corriendo sin red). El núcleo no lo conoce.
    for dep in ["reqwest", "hyper", "ureq", "curl", "tokio", "surf", "attohttpc", "isahc", "tauri-plugin-http", "websocket", "tungstenite"] {
        assert!(!cargo_core.contains(dep) && !cargo_app.contains(dep), "dependencia de red: {dep}");
    }
    assert!(!cargo_core.contains("updater"), "el núcleo de negocio no debe conocer el actualizador");
    let package = leer("package.json");
    for dep in ["axios", "socket.io", "node-fetch", "@tauri-apps/plugin-http", "firebase", "supabase"] {
        assert!(!package.contains(dep), "dependencia de red en el frontend: {dep}");
    }

    // Ningún archivo del frontend ni del núcleo hace peticiones ni carga recursos remotos
    fn visitar(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                visitar(&p, out);
            } else if matches!(p.extension().and_then(|x| x.to_str()), Some("ts" | "tsx" | "css" | "rs" | "html")) {
                out.push(p);
            }
        }
    }
    let mut archivos = Vec::new();
    for d in ["src", "src-tauri/vyra-core/src", "src-tauri/src"] {
        if root.join(d).exists() {
            visitar(&root.join(d), &mut archivos);
        }
    }
    archivos.push(root.join("index.html"));
    assert!(archivos.len() > 10, "no se encontraron los archivos a revisar");
    for f in archivos {
        let t = std::fs::read_to_string(&f).unwrap_or_default();
        for patron in ["fetch(", "XMLHttpRequest", "WebSocket", "http://", "https://", "TcpStream", "UdpSocket", "@import url("] {
            assert!(!t.contains(patron), "{} contiene «{patron}»", f.display());
        }
    }
}

// ───────────────────────────────────────────────────────────────────────────
// 9. Los errores de impresión no alteran una venta confirmada
// ───────────────────────────────────────────────────────────────────────────
#[test]
fn t9_errores_de_impresion_no_alteran_una_venta_confirmada() {
    let env = install();
    let pos = &env.pos;
    let p = product(pos, "Libreta", 116.0, 60.0, 10.0);
    let sesion = pos.open_cash(c(100.0)).unwrap();
    let venta = sell(pos, &[(p, 2.0)], "cash", 300.0);

    let estado = |pos: &Pos| {
        (
            serde_json::to_string(&pos.get_sale(venta.sale.id).unwrap()).unwrap(),
            serde_json::to_string(&pos.cash_summary(sesion.id).unwrap().expected).unwrap(),
            stock_of(pos, p).to_bits(),
            env.count("sales"),
            env.count("payments"),
            env.count("stock_movements"),
        )
    };
    let antes = estado(pos);

    // Impresora sin papel, desconectada y con un fallo grave (pánico del controlador)
    let j1 = pos.print_sale(venta.sale.id, |_| Err("sin papel".into())).unwrap();
    let j2 = pos.print_sale(venta.sale.id, |_| Err("impresora desconectada".into())).unwrap();
    let j3 = pos
        .print_sale(venta.sale.id, |_| -> std::result::Result<(), String> { panic!("el controlador explotó") })
        .unwrap();
    assert_eq!((j1.status.as_str(), j2.status.as_str(), j3.status.as_str()), ("error", "error", "error"));
    assert_eq!(j1.error.as_deref(), Some("sin papel"));
    assert_eq!(estado(pos), antes, "la venta, el pago, el inventario y la caja siguen idénticos");
    assert_eq!(pos.get_sale(venta.sale.id).unwrap().sale.status, "completed");

    // Se puede reintentar hasta que funcione; el ticket contiene lo esencial
    let mut impreso = String::new();
    let j4 = pos
        .print_sale(venta.sale.id, |t| {
            impreso = t.to_string();
            Ok(())
        })
        .unwrap();
    assert_eq!(j4.status, "ok");
    assert!(impreso.contains("V-000001") && impreso.contains("232.00") && impreso.contains("Libreta"), "{impreso}");
    assert_eq!(estado(pos), antes);
    let jobs = pos.list_print_jobs(venta.sale.id).unwrap();
    assert_eq!(jobs.iter().map(|j| j.status.as_str()).collect::<Vec<_>>(), ["error", "error", "error", "ok"]);

    // ESC/POS: los bytes llevan inicialización, CP437 y corte; el fallo tampoco toca la venta
    let mut escpos = Vec::new();
    let e1 = pos.print_sale_escpos(venta.sale.id, |bytes| { escpos = bytes.to_vec(); Ok(()) }).unwrap().expect("el intento correcto se registra");
    assert_eq!(e1.status, "ok");
    assert!(escpos.starts_with(&[0x1B, 0x40]), "falta ESC @");
    assert!(escpos.windows(3).any(|w| w == [0x1B, 0x74, 0x00]), "falta CP437");
    assert!(escpos.ends_with(&[0x1D, 0x56, 0x00]), "falta el corte");
    let e2 = pos.print_sale_escpos(venta.sale.id, |_| Err("sin papel".into())).unwrap().expect("el fallo también se registra");
    assert_eq!(e2.status, "error");
    assert_eq!(e2.error.as_deref(), Some("sin papel"));
    assert_eq!(estado(pos), antes, "la impresión ESC/POS no altera la venta");

    // El registro de impresión hecho desde la interfaz (diálogo del sistema) tampoco toca la venta
    pos.record_print(venta.sale.id, Err("el usuario canceló".into())).unwrap();
    assert_eq!(estado(pos), antes);
    assert!(pos.record_print(9999, Ok(())).is_err(), "no se registran impresiones de ventas que no existen");

    // El negocio sigue funcionando y el cierre cuadra con la venta sin importar la impresora
    sell(pos, &[(p, 1.0)], "cash", 116.0);
    let c = pos.close_cash(c(100.0 + 232.0 + 116.0), None).unwrap();
    approx(c.session.difference.unwrap(), 0.0);
    assert_consistent(pos);
}
