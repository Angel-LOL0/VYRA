//! La bitácora debe ser legible para cualquiera, incluidos los registros antiguos.
mod common;
use common::*;
use vyra_core::describe;

fn d(a: &str, det: &str, u: Option<&str>) -> vyra_core::Described {
    describe(a, det, u, "MXN")
}

#[test]
fn registros_reales_se_leen_en_lenguaje_claro() {
    let x = d("cash.close", "sesión #3: esperado 1234.50, contado 1200.00, diferencia -34.50", Some("ana"));
    assert_eq!(x.title, "Caja cerrada");
    assert!(x.summary.contains("Faltan $34.50 MXN") && x.summary.contains("$1,234.50"), "{}", x.summary);
    assert_eq!(x.level, "warn");
    assert_eq!(d("cash.close", "sesión #3: esperado 10.00, contado 10.00, diferencia +0.00", Some("a")).level, "ok");

    let x = d("sale.create", "V-000007 total 232.00 (cash)", Some("ana"));
    assert!(x.summary.contains("V-000007") && x.summary.contains("$232.00 MXN") && x.summary.contains("efectivo"), "{}", x.summary);

    let x = d("login.failed", "pepe", None);
    assert_eq!(x.level, "alert");
    assert!(x.summary.contains("«pepe»"));

    let x = d("stock.adjust", "Refresco: -3 (waste)", Some("admin"));
    assert!(x.summary.contains("restó 3") && x.summary.contains("merma") && x.summary.contains("Refresco"), "{}", x.summary);

    let x = d("user.save", "trabajador (cashier)", Some("admin"));
    assert!(x.summary.contains("«trabajador»") && x.summary.contains("cajero"), "{}", x.summary);

    let x = d("cash.open", "sesión #4, fondo 500.00", Some("admin"));
    assert!(x.summary.contains("$500.00 MXN"), "{}", x.summary);
    let x = d("cash.movement", "out 50.00: compra de bolsas", Some("ana"));
    assert!(x.title == "Retiro de efectivo" && x.summary.contains("compra de bolsas"), "{}", x.summary);

    // Ninguna acción conocida deja el código crudo como título; las desconocidas no rompen
    for a in ["setup", "db.migrate", "login", "logout", "settings.save", "backup.create", "product.create", "category.create", "customer.save"] {
        let x = d(a, "algo", Some("u"));
        assert!(!x.title.contains('.') && !x.summary.is_empty(), "{a}");
    }
    let x = d("login.lockout", "ana", None);
    assert_eq!((x.level, x.category), ("alert", "Sesión"));
    assert!(x.summary.contains("«ana»"));
    assert_eq!(d("rara.accion", "", None).title, "Evento del sistema");
    assert_eq!(d("cash.close", "formato raro", Some("u")).title, "Caja cerrada");
}

#[test]
fn list_audit_entrega_los_textos() {
    let dir = tempfile::TempDir::new().unwrap();
    let pos = open_in(dir.path());
    pos.setup_first_admin("admin", "Dueño", "contraseña-larga").unwrap();
    let _ = pos.login("nadie", "mal");
    pos.login("admin", "contraseña-larga").unwrap();
    let rows = pos.list_audit(Some(50)).unwrap();
    assert!(rows.iter().all(|r| !r.title.is_empty() && !r.summary.is_empty() && !r.level.is_empty() && !r.category.is_empty()));
    assert!(rows.iter().any(|r| r.action == "login.failed" && r.summary.contains("«nadie»")));
}
