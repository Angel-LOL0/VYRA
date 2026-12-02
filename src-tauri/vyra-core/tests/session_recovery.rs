//! Etapa 4: sesión, permisos al momento y recuperación.
mod common;
use common::*;
use vyra_core::*;
use rusqlite::Connection;
use std::time::Duration;
use tempfile::TempDir;

fn is_unauth<T: std::fmt::Debug>(r: Result<T>) -> bool {
    matches!(r, Err(Error::Unauthenticated))
}

// ───────────────────────────── sesión: el estado real manda ─────────────────────────────

#[test]
fn desactivar_a_un_usuario_cierra_su_sesion_en_la_siguiente_operacion() {
    let env = install();
    env.pos.login(CASHIER_USER, CASHIER_PW).unwrap();
    assert!(env.pos.list_products(None, true).is_ok());
    // Otro medio (p. ej. un administrador desde otra ventana/herramienta) lo desactiva
    env.raw().execute("UPDATE users SET active = 0 WHERE username = ?1", [CASHIER_USER]).unwrap();
    assert!(is_unauth(env.pos.list_products(None, true)), "la sesión no debe sobrevivir a un usuario desactivado");
    assert!(env.pos.current_user().is_none());
    // Y ya no puede volver a entrar
    assert!(env.pos.login(CASHIER_USER, CASHIER_PW).is_err());
}

#[test]
fn bajar_de_rol_surte_efecto_de_inmediato() {
    let env = install();
    admin(&env.pos);
    env.pos.save_user(UserInput {
        id: None, username: "otro".into(), display_name: "Otro admin".into(),
        role: Role::Admin, password: Some("otra-clave-1".into()), active: true,
    }).unwrap();
    assert!(env.pos.list_users().is_ok());
    env.raw().execute("UPDATE users SET role = 'cashier' WHERE username = ?1", [ADMIN_USER]).unwrap();
    assert!(
        matches!(env.pos.list_users(), Err(Error::Forbidden(_))),
        "el administrador degradado no puede seguir usando funciones de administrador"
    );
    assert_eq!(env.pos.current_user().unwrap().role, Role::Cashier);
}

#[test]
fn un_usuario_borrado_o_sin_sesion_no_opera() {
    let env = install();
    env.pos.logout().unwrap();
    assert!(is_unauth(env.pos.list_users()));
    admin(&env.pos);
    env.raw().execute_batch("PRAGMA foreign_keys=OFF; DELETE FROM users WHERE username='admin';").unwrap();
    assert!(is_unauth(env.pos.list_users()));
}

// ───────────────────────────── límite de intentos de login ─────────────────────────────

#[test]
fn tras_varios_fallos_el_usuario_se_bloquea_aunque_use_la_clave_correcta() {
    let env = install();
    env.pos.logout().unwrap();
    env.pos.set_login_lockout(3, Duration::from_millis(400));
    for _ in 0..2 {
        let e = env.pos.login(CASHIER_USER, "mal").unwrap_err().to_string();
        assert!(e.contains("incorrectos"), "{e}");
    }
    let e = env.pos.login(CASHIER_USER, "mal").unwrap_err().to_string();
    assert!(e.contains("Demasiados intentos"), "{e}");
    // Bloqueado: ni la clave correcta entra
    let e = env.pos.login(CASHIER_USER, CASHIER_PW).unwrap_err().to_string();
    assert!(e.contains("Demasiados intentos"), "{e}");
    assert!(env.pos.current_user().is_none());
    // Otro usuario no se ve afectado
    assert!(env.pos.login(ADMIN_USER, ADMIN_PW).is_ok());
    env.pos.logout().unwrap();
    // Al vencer el bloqueo vuelve a funcionar
    std::thread::sleep(Duration::from_millis(500));
    assert!(env.pos.login(CASHIER_USER, CASHIER_PW).is_ok());
    // Quedó registrado
    assert_eq!(
        env.raw().query_row("SELECT COUNT(*) FROM audit_log WHERE action='login.lockout'", [], |r| r.get::<_, i64>(0)).unwrap(),
        1
    );
}

#[test]
fn un_acceso_correcto_reinicia_el_contador() {
    let env = install();
    env.pos.logout().unwrap();
    env.pos.set_login_lockout(3, Duration::from_secs(60));
    for _ in 0..2 {
        assert!(env.pos.login(CASHIER_USER, "mal").is_err());
    }
    env.pos.login(CASHIER_USER, CASHIER_PW).unwrap();
    env.pos.logout().unwrap();
    for _ in 0..2 {
        let e = env.pos.login(CASHIER_USER, "mal").unwrap_err().to_string();
        assert!(e.contains("incorrectos"), "{e}");
    }
    assert!(env.pos.login(CASHIER_USER, CASHIER_PW).is_ok(), "2 fallos tras un éxito no bloquean");
}

#[test]
fn usuarios_inexistentes_tambien_se_limitan_sin_revelar_si_existen() {
    let env = install();
    env.pos.logout().unwrap();
    env.pos.set_login_lockout(2, Duration::from_secs(60));
    let a = env.pos.login("fantasma", "x").unwrap_err().to_string();
    let b = env.pos.login("fantasma", "x").unwrap_err().to_string();
    assert!(a.contains("incorrectos") && b.contains("Demasiados"), "{a} / {b}");
}

// ───────────────────────────── recuperación: restaurar ─────────────────────────────

/// Respaldo en el formato de la versión anterior (v1: importes REAL en pesos).
fn respaldo_v1() -> TempDir {
    let dir = TempDir::new().unwrap();
    let conn = Connection::open(dir.path().join("viejo.db")).unwrap();
    conn.execute_batch(include_str!("common/v1_schema.sql")).unwrap();
    conn.execute_batch(
        r#"
        INSERT INTO products (id, sku, name, price, cost, stock, track_stock) VALUES (1, 'A', 'Del respaldo', 25.99, 10, 4, 1);
        INSERT INTO stock_movements (product_id, kind, quantity, note) VALUES (1,'initial',4,'x');
        PRAGMA user_version = 1;
        "#,
    )
    .unwrap();
    dir
}

#[test]
fn restaurar_un_respaldo_de_la_version_anterior_lo_migra_a_centavos() {
    let env = install();
    let viejo = respaldo_v1();
    env.pos.restore_backup(&viejo.path().join("viejo.db")).unwrap();
    assert!(env.pos.current_user().is_none(), "tras restaurar hay que iniciar sesión de nuevo");
    assert_eq!(env.pos.schema_version().unwrap(), 2);
    assert!(env.pos.needs_setup().unwrap());
    env.pos.setup_first_admin("admin", "Dueño", "contraseña-larga").unwrap();
    let p = env.pos.list_products(None, true).unwrap();
    assert_eq!((p[0].name.as_str(), p[0].price), ("Del respaldo", 2_599));
    // No quedaron archivos de trabajo junto al respaldo
    let sobras: Vec<_> = std::fs::read_dir(viejo.path()).unwrap().flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("pos-restore-")).collect();
    assert!(sobras.is_empty());
}

#[test]
fn un_respaldo_que_no_se_puede_restaurar_deja_todo_intacto() {
    let env = install();
    let id = product(&env.pos, "Mío", 10.0, 5.0, 3.0);
    // Respaldo "válido" a simple vista pero con la tabla de pagos mutilada → no migra
    let viejo = respaldo_v1();
    let bad = viejo.path().join("viejo.db");
    Connection::open(&bad).unwrap().execute_batch("ALTER TABLE payments DROP COLUMN tendered;").unwrap();
    let err = env.pos.restore_backup(&bad).unwrap_err().to_string();
    assert!(!err.is_empty());
    // Sin cambios: misma sesión, mismos datos, base íntegra
    assert!(env.pos.current_user().is_some(), "una restauración fallida no cierra la sesión");
    assert_eq!(find(&env.pos, id).name, "Mío");
    assert_eq!(env.pos.schema_version().unwrap(), 2);
    assert_consistent(&env.pos);
}

#[test]
fn restaurar_archivos_invalidos_da_errores_claros() {
    let env = install();
    let d = TempDir::new().unwrap();
    assert!(env.pos.restore_backup(&d.path().join("no-existe.db")).unwrap_err().to_string().contains("no existe"));
    std::fs::write(d.path().join("basura.db"), b"esto no es sqlite, es texto").unwrap();
    assert!(env.pos.restore_backup(&d.path().join("basura.db")).unwrap_err().to_string().contains("no es una base de datos"));
    // Solo un administrador restaura sobre una instalación con usuarios
    env.pos.login(CASHIER_USER, CASHIER_PW).unwrap();
    let ok = env.backup_dir().join("x.db");
    env.pos.login(ADMIN_USER, ADMIN_PW).unwrap();
    env.pos.create_backup(&ok).unwrap();
    env.pos.login(CASHIER_USER, CASHIER_PW).unwrap();
    assert!(matches!(env.pos.restore_backup(&ok), Err(Error::Forbidden(_))));
}
