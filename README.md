# VYRA · Tauri + Rust + React

Punto de venta de escritorio para cualquier negocio. Funciona **100 % local (sin Internet) por defecto**: SQLite embebido y CSP que bloquea cualquier recurso externo. Las actualizaciones son **opcionales** y las activa cada equipo desde *Sistema → Actualizaciones*.

> **Nombre provisional:** el proyecto se publica como **VYRA** mientras se decide el nombre oficial y público. Los identificadores técnicos (`com.vyra.pos`, paquete `vyra`) también son provisionales.

📖 **Documentación técnica completa:** [DOCUMENTACION.md](./doc/DOCUMENTACION.md)

## Publicación por fragmentos

El historial se construye en entregas pequeñas y verificables, no en un único volcado:

1. Cada commit contiene **un solo cambio lógico** y pasa las pruebas que le corresponden.
2. `main` se empuja después de cada entrega (un push por fragmento), para revisar cada paso por separado.
3. Las versiones se etiquetan como `v0.1.0-alpha.N`; el workflow crea un **borrador de prerelease** (nunca publica automáticamente la versión final).
4. Solo cuando se aprueba un borrador se marca como publicado. Cuando se elija el nombre oficial, se hará un único commit de renombrado sobre esta base.

> Nota de datos: al cambiar el identificador a `com.vyra.pos`, la carpeta de datos en Windows pasa a `%APPDATA%\com.vyra.pos\`. No hay versión pública previa; si existiera una instalación local con datos, hay que copiar `pos.db` y `backups\` a la nueva ruta.

## Arquitectura

```
src/                       React + TypeScript (interfaz)
src-tauri/vyra-core/        TODA la lógica de negocio en Rust, SIN dependencia de Tauri → se prueba en cualquier máquina
src-tauri/src/lib.rs       Capa Tauri: comandos delgados que solo llaman a vyra-core
```

Los permisos se validan en Rust (no en la interfaz): ocultar un botón nunca es la única defensa.

## Funciones vitales (en `vyra-core`)

| #   | Función                     | Dónde                                                                                       |
| --- | --------------------------- | ------------------------------------------------------------------------------------------- |
| 1   | Crear un producto           | `catalog.rs` → `save_product` (stock inicial queda en el kardex)                            |
| 2   | Abrir una caja              | `cash.rs` → `open_cash` (una sola abierta a la vez, también por índice único en BD)         |
| 3   | Registrar una venta         | `sales.rs` → `create_sale`                                                                  |
| 4   | Descontar existencias       | dentro de `create_sale`, con candado: nunca deja stock negativo                             |
| 5   | Registrar el pago           | tabla `payments` (recibido, cambio, método)                                                 |
| 6   | Cerrar la caja              | `cash.rs` → `close_cash` (arqueo esperado vs. contado; exige observación si hay diferencia) |
| 7   | Consultar el historial      | `list_sales`, `get_sale`, kardex, cortes, bitácora                                          |
| 8   | Comprobar que todo coincide | `verify.rs` → `verify_integrity`                                                            |

### Funciones añadidas por necesidad

Usuarios y roles (administrador / cajero, contraseñas con Argon2) · recuperación del administrador desde la pantalla de acceso · bitácora de auditoría · idempotencia de cobros (`clientToken`) · cancelación de ventas con devolución de stock · entradas/retiros de efectivo · respaldo manual y automático al cerrar caja (rotación de 14) · restauración de respaldo · exportar/importar perfil (catálogo + ajustes) · importar/exportar inventario en CSV o Excel con vista previa · impresión directa ESC/POS en Windows con respaldo al diálogo del sistema · registro de intentos de impresión · ticket en texto de 40 columnas · descuento máximo configurable para cajeros.

## Roles

**Cajero**: vender (precios fijos, descuento global hasta el % configurado), abrir caja, cerrar la que él abrió, ver solo sus ventas, alta/edición de clientes.
**Administrador**: todo lo anterior sin límite, más productos, inventario, cancelaciones, reportes, usuarios, ajustes, respaldos, perfiles, verificación y bitácora.

## Sesión, permisos y recuperación

**Modelo de sesión (alcance real):** una instalación local = una sola sesión activa a la vez (una ventana/terminal). No hay sesiones simultáneas ni multiusuario en red.

- La sesión guarda solo _quién_ es; el rol y si sigue activo se leen de la base en **cada operación**, así que desactivar a un usuario o bajarlo de rol surte efecto de inmediato.
- **Intentos de login:** 5 fallos seguidos para un mismo usuario lo bloquean 30 s (también a nombres inexistentes, con el mismo mensaje). Un acceso correcto reinicia el contador; el bloqueo queda en la bitácora. El contador vive en memoria: reiniciar el programa lo reinicia.
- **Restaurar un respaldo:** se copia a un archivo temporal, se migra y verifica allí, y solo entonces se vuelca (de forma atómica) a la base real. Si algo falla, la base actual y la sesión quedan intactas. Un respaldo de una versión anterior se migra al restaurarlo (p. ej. importes en pesos → centavos).
- **Contraseña olvidada del administrador:** en la pantalla de acceso, «¿Olvidaste la contraseña?» pide el usuario administrador, la contraseña nueva y la frase `RESTABLECER`. No inicia sesión: hay que entrar después con la contraseña nueva. Solo funciona con un administrador activo, se rechaza si hay una sesión abierta y queda en la bitácora. Cualquiera con acceso físico al equipo puede usarla, igual que puede copiar o borrar `pos.db`.

## Pruebas

```bash
./scripts/run-tests.sh          # todo (núcleo + jornada sin red + frontend + typecheck)
cd src-tauri && cargo test -p vyra-core
pnpm test                       # 70 pruebas de Vitest (lógica, carrito, impresión, catálogo y actualizador)
```

| Requisito                                       | Prueba (`src-tauri/vyra-core/tests/`)                                                                                                         |
| ----------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Venta descuenta inventario                      | `required_tests.rs::t1_*`                                                                                                                    |
| Interrumpir transacción → sin venta incompleta  | `t2_*` (fallos inyectados + pánico) y `t2b_*` (el proceso muere con `abort()`; se comprueba `SIGABRT` y que al reabrir no hay nada a medias) |
| Cobrar dos veces la misma operación             | `t3_*` (secuencial y 8 hilos simultáneos)                                                                                                    |
| Cierre de caja y arqueo                         | `t4_*`                                                                                                                                       |
| Restaurar respaldo en otra instalación          | `t5_*`                                                                                                                                       |
| Importar perfil sin perder productos            | `t6_*`                                                                                                                                       |
| Catálogo CSV/Excel: vista previa, fusión, stock | `catalog_io.rs` (11 pruebas: acentos, coma decimal, Windows-1252, duplicados, kardex)                                                          |
| Cajero no autorizado                            | `t7_*` (≈30 operaciones prohibidas)                                                                                                          |
| Jornada sin Internet                            | `t8_*` (150 ventas, dos usuarios, cancelación, reinicio) + `t8b_*` (sin dependencias de red)                                                 |
| Error de impresión no altera la venta           | `t9_*`                                                                                                                                       |
| Lógica de UI (centavos, carrito, cobro, print)  | `src/**/*.test.{ts,tsx}` con Vitest (`pnpm test`, 70 pruebas)                                                                                |
| Bitácora legible (también registros antiguos)   | `audit_text.rs`                                                                                                                              |
| Sesión, bloqueo de login y restauración segura  | `session_recovery.rs`                                                                                                                        |
| Migración con 5,000 ventas, centavo por centavo | `migration_volume.rs`                                                                                                                        |
| Flujo vital completo                            | `vital_flow.rs`                                                                                                                              |
| El verificador SÍ detecta descuadres            | `integrity_extras.rs` (corrompe la BD a propósito)                                                                                           |

`t8` también se ejecutó dentro de `unshare -rn` (espacio de red con solo `lo`). Las pruebas se validaron con mutaciones: se sabotearon 12 puntos del código (idempotencia, descuento de stock, arqueo, permisos, importación, restauración, atomicidad, impresión y el verificador) y cada sabotaje fue detectado por su prueba.

## Bitácora

Cada evento se muestra con un título, una frase clara (quién, qué y cuánto), un nivel (Info / Correcto / Atención / Alerta) y un área. Hay búsqueda, filtro por área, «Solo lo importante» y «Datos técnicos» (código original). El texto se genera al consultar, así que los registros antiguos también se ven claros.

## Ejecutar la app

Requisitos: Node 18+, Rust estable y los [prerrequisitos de Tauri 2](https://v2.tauri.app/start/prerequisites/).

```bash
pnpm install
pnpm tauri dev         # desarrollo
pnpm tauri build       # instalador
```

Primer arranque: crea el administrador (o restaura un respaldo). Los datos viven en la carpeta de datos de la app (`pos.db` y `backups/`).

## Actualizaciones (opcionales)

La capacidad de actualizarse viene incluida, pero **está apagada por defecto**. Se configura por equipo en
**Sistema → Actualizaciones** (solo administradores):

| Modo | Qué hace |
| --- | --- |
| Desactivadas (por defecto) | No consulta Internet. Comportamiento 100 % local. |
| Avisar | Al iniciar consulta si hay versión nueva; solo avisa y el usuario decide. |
| Automático | Al iniciar descarga, instala y reinicia la app (antes de empezar a vender). |

Las actualizaciones se publican con `.github/workflows/release.yml` en GitHub Releases. Para que la app las vea, el
release debe estar **publicado** (no en borrador) y **sin** la marca *prerelease*: el manifiesto se lee de
`/releases/latest/download/latest.json`.

Firma (obligatoria para que la app acepte la actualización):

1. Genera el par de llaves una sola vez: `pnpm tauri signer generate -w <ruta>/vyra.key`.
2. Copia el contenido de `vyra.key.pub` en `plugins.updater.pubkey` de `src-tauri/tauri.conf.json`.
3. Guarda en GitHub → Settings → Secrets → Actions: `TAURI_SIGNING_PRIVATE_KEY` (contenido de `vyra.key`) y, si tiene contraseña, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Nunca subas la llave privada al repositorio.
4. Sube la versión en `package.json`, `src-tauri/tauri.conf.json` y `src-tauri/Cargo.toml`, y publica un tag `vX.Y.Z`.

`pnpm tauri build` local exige `bundle.createUpdaterArtifacts`, así que necesita las variables de firma. Para compilar
sin firmar en tu máquina puedes usar `pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'`.

## Compatibilidad con bases de datos de versiones anteriores

Al arrancar, la app detecta una `pos.db` creada por la primera versión (sin usuarios, pagos ni bitácora) y la **migra automáticamente**, en una sola transacción (o se aplica completa o no se toca nada):

- Antes guarda una copia: `pos.db.premigracion` junto a `pos.db`.
- Agrega las columnas nuevas, crea las tablas nuevas y reconstruye lo que faltaba: el pago de cada venta antigua, el vínculo de cada movimiento de inventario con su venta, qué partidas controlaban inventario y la diferencia de cada arqueo.
- Conserva productos, clientes, ventas, cajas, kardex y ajustes. Como no había usuarios, la primera vez se pide crear el administrador.
- Si el formato no es reconocible, muestra un error claro y no modifica nada.

Ubicación de los datos en Windows: `%APPDATA%\com.vyra.pos\` (`pos.db`, `backups\`). Pruebas: `vyra-core/tests/migration.rs` (usa el esquema literal de la versión anterior).

## Limitaciones conocidas

- Los importes son enteros en centavos (`INTEGER`), con tope de 999,999,999.99 por importe y por efectivo en caja, y hasta 1,000,000 de unidades por partida. Las existencias y cantidades sí son decimales (`REAL`) porque pueden venderse por peso o volumen.
- La impresión directa ESC/POS funciona en Windows con una impresora térmica instalada y su nombre exacto configurado en **Ajustes → Impresora térmica**. Si el nombre está vacío o el envío RAW falla, se abre el diálogo del sistema sobre un área de 80 mm y el intento queda registrado; la venta nunca se modifica. No hay selector de impresoras ni soporte para 58 mm: el nombre se escribe a mano.
- El instalador no está firmado digitalmente: Windows puede mostrarlo como «editor desconocido» en SmartScreen. Las actualizaciones (si el equipo las activa) sí van firmadas con la llave del actualizador.
- El catálogo se puede cargar desde **CSV o Excel (.xlsx/.xls/.ods)** en **Productos → Importar / Exportar**: primero se muestra una vista previa con las filas que fallan y no se escribe nada hasta corregirlas. Los productos existentes se identifican por SKU, código de barras o nombre; sus existencias **no se pisan** salvo que se marque la opción, y todo cambio deja movimiento en el kardex. No se importan imágenes, variantes ni recetas.
- Cada producto tiene un solo precio (sin mayoreo/menudeo) y los clientes no manejan crédito ni abonos.
- El corte de caja se consulta en pantalla, pero no se imprime.
- La interfaz muestra una pantalla de recuperación si una pantalla falla, pero no envía reportes automáticos: el detalle queda en la consola local.
- El respaldo automático se genera al cerrar la caja; si nunca se cierra, conviene crear respaldos manuales.
- Un respaldo restaurado reemplaza TODOS los datos (se conserva una copia `pos-prerestore-*.db`).
- Una venta cancelada solo se permite mientras su caja siga abierta; devoluciones posteriores al cierre no están implementadas.
