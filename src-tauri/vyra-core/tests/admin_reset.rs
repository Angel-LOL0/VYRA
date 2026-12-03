//! Recuperación del administrador desde la pantalla de acceso.
mod common;
use common::*;
use std::time::Duration;
use vyra_core::*;

#[test]
fn restablece_la_contrasena_sin_iniciar_sesion() {
    let env = install();
    env.pos.logout().unwrap();

    env.pos
        .reset_admin_password(ADMIN_USER, "nueva-clave-1", "RESTABLECER")
        .unwrap();

    assert!(env.pos.current_user().is_none(), "no debe iniciar sesión solo");
    assert!(
        env.pos.login(ADMIN_USER, ADMIN_PW).is_err(),
        "la contraseña anterior ya no debe servir"
    );
    let user = env.pos.login(ADMIN_USER, "nueva-clave-1").unwrap();
    assert_eq!(user.username, ADMIN_USER);
}

#[test]
fn exige_la_frase_de_confirmacion() {
    let env = install();
    env.pos.logout().unwrap();

    let err = env
        .pos
        .reset_admin_password(ADMIN_USER, "nueva-clave-1", "CONFIRMAR")
        .unwrap_err();
    assert!(err.to_string().contains("RESTABLECER"), "{err}");

    // La contraseña no cambió: la de siempre sigue entrando.
    assert!(env.pos.login(ADMIN_USER, ADMIN_PW).is_ok());
}

#[test]
fn rechaza_a_un_cajero() {
    let env = install();
    env.pos.logout().unwrap();

    let err = env
        .pos
        .reset_admin_password(CASHIER_USER, "nueva-clave-1", "RESTABLECER")
        .unwrap_err();
    assert!(err.to_string().contains("administrador"), "{err}");

    assert!(env.pos.login(CASHIER_USER, CASHIER_PW).is_ok());
}

#[test]
fn rechaza_un_usuario_inexistente() {
    let env = install();
    env.pos.logout().unwrap();

    let err = env
        .pos
        .reset_admin_password("fantasma", "nueva-clave-1", "RESTABLECER")
        .unwrap_err();
    assert!(err.to_string().contains("No existe"), "{err}");
}

#[test]
fn rechaza_un_administrador_desactivado() {
    let env = install();
    let id = env
        .pos
        .save_user(UserInput {
            id: None,
            username: "jefe".into(),
            display_name: "Jefe".into(),
            role: Role::Admin,
            password: Some("jefe-1234".into()),
            active: true,
        })
        .unwrap();
    env.pos
        .save_user(UserInput {
            id: Some(id),
            username: "jefe".into(),
            display_name: "Jefe".into(),
            role: Role::Admin,
            password: None,
            active: false,
        })
        .unwrap();
    env.pos.logout().unwrap();

    let err = env
        .pos
        .reset_admin_password("jefe", "nueva-clave-1", "RESTABLECER")
        .unwrap_err();
    assert!(err.to_string().contains("no es un administrador activo"), "{err}");

    // El administrador activo sí se puede recuperar.
    env.pos
        .reset_admin_password(ADMIN_USER, "nueva-clave-1", "RESTABLECER")
        .unwrap();
    assert!(env.pos.login(ADMIN_USER, "nueva-clave-1").is_ok());
}

#[test]
fn rechaza_contrasenas_cortas() {
    let env = install();
    env.pos.logout().unwrap();

    let err = env
        .pos
        .reset_admin_password(ADMIN_USER, "corta", "RESTABLECER")
        .unwrap_err();
    assert!(err.to_string().contains("al menos 8"), "{err}");
    assert!(env.pos.login(ADMIN_USER, ADMIN_PW).is_ok());
}

#[test]
fn no_se_usa_con_una_sesion_abierta() {
    let env = install(); // queda con la sesión del administrador abierta

    let err = env
        .pos
        .reset_admin_password(ADMIN_USER, "nueva-clave-1", "RESTABLECER")
        .unwrap_err();
    assert!(err.to_string().contains("Cierra la sesión"), "{err}");
    assert!(env.pos.login(ADMIN_USER, ADMIN_PW).is_ok());
}

#[test]
fn libera_el_bloqueo_por_intentos_fallidos() {
    let env = install();
    env.pos.set_login_lockout(1, Duration::from_secs(300));
    env.pos.logout().unwrap();

    assert!(env.pos.login(ADMIN_USER, "mala").is_err());
    assert!(
        env.pos.login(ADMIN_USER, ADMIN_PW).is_err(),
        "debía estar bloqueado por el intento fallido"
    );

    env.pos
        .reset_admin_password(ADMIN_USER, "nueva-clave-1", "RESTABLECER")
        .unwrap();
    assert!(
        env.pos.login(ADMIN_USER, "nueva-clave-1").is_ok(),
        "el bloqueo ya no aplica con la contraseña nueva"
    );
}

#[test]
fn no_toca_las_demas_cuentas() {
    let env = install();
    env.pos.logout().unwrap();

    env.pos
        .reset_admin_password(ADMIN_USER, "nueva-clave-1", "RESTABLECER")
        .unwrap();

    assert!(env.pos.login(CASHIER_USER, CASHIER_PW).is_ok());
}

#[test]
fn queda_en_la_bitacora() {
    let env = install();
    env.pos.logout().unwrap();
    env.pos
        .reset_admin_password(ADMIN_USER, "nueva-clave-1", "RESTABLECER")
        .unwrap();
    env.pos.login(ADMIN_USER, "nueva-clave-1").unwrap();

    let entries = env.pos.list_audit(None).unwrap();
    let entry = entries
        .iter()
        .find(|e| e.action == "admin.reset")
        .expect("el restablecimiento debe quedar en la bitácora");
    assert_eq!(entry.title, "Contraseña de administrador restablecida");
    assert_eq!(entry.category, "Usuarios");
    assert_eq!(entry.level, "alert");
    assert_eq!(entry.username, None);
    assert!(entry.summary.contains(ADMIN_USER), "{}", entry.summary);
}
