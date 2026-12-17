# Documentación técnica del proyecto VYRA (Tauri + Rust + React)

**Versión del documento:** 1.0 · **Fecha:** 2026-11-21
**Versión de la aplicación:** `0.1.0` · **Identificador:** `com.vyra.pos`

---

## Índice

1. [Visión general](#1-visión-general)
2. [Stack tecnológico y requisitos](#2-stack-tecnológico-y-requisitos)
3. [Arquitectura](#3-arquitectura)
4. [Estructura del repositorio](#4-estructura-del-repositorio)
5. [Instalación, ejecución y empaquetado](#5-instalación-ejecución-y-empaquetado)
6. [Modelo de datos](#6-modelo-de-datos)
7. [API: comandos Tauri y capa frontend](#7-api-comandos-tauri-y-capa-frontend)
8. [Flujos de negocio](#8-flujos-de-negocio)
9. [Roles y permisos](#9-roles-y-permisos)
10. [Seguridad e integridad](#10-seguridad-e-integridad)
11. [Interfaz de usuario](#11-interfaz-de-usuario)
12. [Pruebas](#12-pruebas)
13. [Operación y mantenimiento](#13-operación-y-mantenimiento)
14. [Limitaciones y deudas técnicas](#14-limitaciones-y-deudas-técnicas)
15. [Glosario](#15-glosario)
16. [Referencia rápida de archivos](#16-referencia-rápida-de-archivos)

---

## 1. Visión general

### 1.1 Qué es

VYRA es un **punto de venta de escritorio 100 % local por defecto**. No requiere Internet para funcionar: toda la información vive en una base SQLite embebida junto a la aplicación, y la política de seguridad (CSP) bloquea explícitamente cualquier recurso externo. La única función que puede usar la red es el **actualizador**, que está apagado por defecto y solo se activa por equipo desde *Sistema → Actualizaciones*.

Está pensado para un negocio físico pequeño o mediano: alta de productos, cobro en efectivo/tarjeta/transferencia, control de inventario, caja con arqueo, clientes, reportes, bitácora de auditoría y respaldos.

### 1.2 Principios de diseño

| Principio | Cómo se aplica |
| --- | --- |
| **Local-first** | Sin servidor ni red. SQLite con `WAL` + `synchronous = FULL`; una venta confirmada sobrevive a un corte de luz. La única excepción es el actualizador opcional, apagado por defecto. |
| **Dinero entero** | Todos los importes son `i64` en **centavos** de extremo a extremo (Rust, SQLite y React). Nunca `f64`. |
| **Autoridad en el backend** | Los permisos se validan en `vyra-core` (Rust). Ocultar un botón en la UI nunca es la única defensa. |
| **Sesión viva** | La sesión guarda solo el `id` de usuario; en cada operación se recarga el usuario desde la BD. Desactivar un usuario o cambiar su rol surte efecto inmediato. |
| **Atomicidad** | Venta, cancelación, caja, ajustes, usuarios, migraciones e importación usan transacciones `Immediate`. |
| **Auditabilidad** | Cada operación relevante escribe en `audit_log`; la bitácora se traduce a lenguaje natural al consultarse. |
| **Recuperación segura** | Respaldos con `VACUUM INTO`, validados antes de usarse; restauración por fases con copia previa y volcado atómico. |
| **Verificación explícita** | `verify_integrity` recalcula stock, impuestos, pagos y arqueos desde los registros primarios. |

### 1.3 Funciones vitales

| # | Función | Ubicación en el núcleo |
| --- | --- | --- |
| 1 | Crear un producto (el stock inicial queda en el kardex) | `catalog.rs::save_product` |
| 2 | Abrir una caja (solo una abierta a la vez) | `cash.rs::open_cash` |
| 3 | Registrar una venta | `sales.rs::create_sale` |
| 4 | Descontar existencias con candado (nunca stock negativo) | `sales.rs::create_sale` |
| 5 | Registrar el pago (recibido, cambio, método) | tabla `payments` |
| 6 | Cerrar la caja (arqueo esperado vs. contado) | `cash.rs::close_cash` |
| 7 | Consultar historial, kardex, cortes y bitácora | `sales.rs`, `inventory.rs`, `cash.rs`, `audit.rs` |
| 8 | Comprobar que todo coincide | `verify.rs::verify_integrity` |

### 1.4 Funcionalidades adicionales

- Usuarios y roles (**administrador / cajero**) con contraseñas **Argon2**.
- Bitácora de auditoría con texto legible, filtros y «datos técnicos».
- **Idempotencia de cobros** mediante `clientToken` (doble clic o reintento no duplica la venta).
- Cancelación de ventas con devolución de stock (solo mientras la caja siga abierta).
- Entradas y retiros de efectivo con motivo obligatorio.
- Respaldos manuales y **automáticos al cerrar caja** (rotación de 14 archivos).
- Restauración validada y con migración incluida.
- **Perfiles portátiles** (JSON): catálogo + clientes + ajustes, sin usuarios ni ventas.
- **Inventario en CSV/Excel:** vista previa antes de escribir, fusión por SKU/código/nombre y exportación/plantilla.
- Impresión directa ESC/POS en Windows por el spooler (RAW), con respaldo al diálogo del sistema.
- Registro de intentos de impresión (el fallo nunca altera la venta).
- Ticket en texto de 40 columnas para impresoras térmicas ESC/POS.
- Descuento máximo configurable para cajeros.
- Migración automática de bases de versiones anteriores.

---

## 2. Stack tecnológico y requisitos

### 2.1 Dependencias principales

| Capa | Tecnología | Versión / detalle |
| --- | --- | --- |
| Escritorio | **Tauri 2** | `tauri = "2"`, `tauri-plugin-dialog = "2"` |
| Backend | **Rust 2021** | Crate `vyra-core` + crate `vyra-tauri` (`vyra_tauri_lib`) |
| Base de datos | **SQLite** | `rusqlite 0.32`, features `bundled` + `backup` |
| Criptografía | **Argon2 0.5** | Hash de contraseñas con salt aleatorio (`OsRng`) |
| Serialización | `serde` / `serde_json` 1 | DTOs con `rename_all = "camelCase"` |
| Inventario CSV/Excel | `calamine 0.39`, `csv 1.4`, `rust_xlsxwriter 0.105`, `encoding_rs 0.8` | Lee `.xlsx/.xls/.ods`; CSV con detección de delimitador y codificación; exporta ambos formatos |
| Frontend | **React 18 + TypeScript 5.5** | JSX automático, `strict: true`, `noEmit` |
| Bundler | **Vite 5.4** | Servidor en `http://localhost:1420`, `strictPort` |
| Plugin React | `@vitejs/plugin-react` 4.3 | — |
| API IPC | `@tauri-apps/api ^2`, `@tauri-apps/plugin-dialog ^2` | `invoke` y diálogos nativos |
| Estilos | CSS puro | Tema oscuro, variables CSS, `@media print` |
| Pruebas | `cargo test` + `tempfile 3`; **Vitest 3** + Testing Library | 81 pruebas de núcleo y 70 de interfaz |

### 2.2 Requisitos previos

- **Node.js 18+** con `pnpm` (gestor único del proyecto).
- **Rust estable** (toolchain con `cargo`).
- Prerrequisitos nativos de [Tauri 2](https://v2.tauri.app/start/prerequisites/) (Webview2 en Windows, GTK/WebKit en Linux, etc.).
- Para las pruebas de red aisladas: Linux con `unshare` (util-linux). En macOS/Windows se omite esa etapa.

### 2.3 Optimizaciones de compilación

`src-tauri/Cargo.toml` eleva `opt-level = 3` en `argon2`, `blake2` y `libsqlite3-sys` durante el desarrollo, porque el hash y SQLite son lentos sin optimizar. El perfil `release` usa `opt-level = "s"`, `lto = true`, `codegen-units = 1` y `strip = true` para reducir el tamaño del instalador.

---

## 3. Arquitectura

### 3.1 Diagrama de capas

``` txt
┌──────────────────────────────────────────────────────────────────┐
│  INTERFAZ (src/)                                                 │
│  React 18 + TypeScript · Vite                                   │
│  App.tsx → context.tsx → pages/*/ → components/               │
│  api.ts (46 wrappers → invoke)                                  │
└───────────────────────────┬──────────────────────────────────────┘
                            │ IPC (tauri::invoke, parámetros camelCase)
┌───────────────────────────▼──────────────────────────────────────┐
│  CAPA TAURI (src-tauri/src/lib.rs)                               │
│  50 comandos #[tauri::command(async)] · generate_handler!         │
│  Estado compartido: State<Pos> · plugin dialog · setup BD        │
│  Comandos DELGADOS: solo delegan y propagan errores              │
└───────────────────────────┬──────────────────────────────────────┘
                            │ llamadas directas a métodos de `Pos`
┌───────────────────────────▼──────────────────────────────────────┐
│  NÚCLEO (src-tauri/vyra-core/) — sin dependencia de Tauri         │
│  lib.rs (Pos, sesión) · auth · catalog · customers · inventory   │
│  sales · cash · reports · settings · backup · profile · printing  │
│  audit · verify · money · db · models · error                    │
└───────────────────────────┬──────────────────────────────────────┘
                            │ rusqlite
┌───────────────────────────▼──────────────────────────────────────┐
│  SQLite embebido: <app_data_dir>/pos.db                          │
│  WAL · synchronous=FULL · foreign_keys=ON · backup copies        │
└──────────────────────────────────────────────────────────────────┘
```

### 3.2 Flujo de una operación

``` txt
Usuario (clic)
   → componente React (pages/Sales.tsx)
   → api.createSale(input)                    // api.ts, clientToken
   → invoke("create_sale", { input })          // @tauri-apps/api/core
   → #[tauri::command] create_sale(pos, input) // src-tauri/src/lib.rs
   → pos.create_sale(input)                    // vyra-core/sales.rs
   → valida sesión y permisos (Pos::user / Pos::admin)
   → transacción Immediate: token → caja → líneas → stock → pago → auditoría → COMMIT
   → SaleDetail (replayed = true si el token ya existía)
   → serde serializa camelCase → React muestra ticket y total
```

### 3.3 Módulos del núcleo (`vyra-core/src`)

| Módulo | Responsabilidad |
| --- | --- |
| `lib.rs` | Struct `Pos`, apertura de BD, sesión en memoria, `SCHEMA_VERSION = 2`, re-exports, constantes de redondeo. |
| `db.rs` | Esquema completo, `PRAGMA`, migraciones v1/v2, copias `premigracion`, comprobación de tablas/columnas. |
| `models.rs` | DTOs públicos (serde camelCase). Dinero `i64`, cantidades `f64`. |
| `error.rs` | `Error::{Msg, Forbidden, Unauthenticated}`; serialización como texto plano. |
| `money.rs` | Centavos: `MAX_MONEY`, `MAX_QTY`, redondeo mitad-afuera, reparto de descuento, impuesto incluido. |
| `auth.rs` | Setup inicial, login/logout, Argon2, bloqueo por intentos, usuarios, cambio de contraseña y recuperación del administrador. |
| `catalog.rs` | Categorías y productos (baja lógica, validaciones, kardex inicial). |
| `customers.rs` | Clientes y total gastado. |
| `inventory.rs` | Ajustes de stock y kardex. |
| `inventory_io.rs` | Importación CSV/Excel con vista previa y fusión; exportación de catálogo y plantilla. |
| `sales.rs` | Ventas, idempotencia, descuentos, impuestos, cancelación, `Fault` para pruebas. |
| `cash.rs` | Apertura, movimientos, resumen y cierre con arqueo; cajero ve solo su caja. |
| `reports.rs` | Dashboard y reportes por día/producto/método de pago. |
| `settings.rs` | Lectura y validación de ajustes (whitelist de 8 claves, incluida la impresora). |
| `backup.rs` | Respaldos, rotación, validación y restauración por fases. |
| `profile.rs` | Exportación/importación de perfil JSON (fusión, sin ventas ni usuarios). |
| `printing.rs` | Ticket de 40 columnas, codificación ESC/POS (CP437) y registro de intentos de impresión. |
| `audit.rs` | Escritura y traducción de la bitácora a texto legible. |
| `verify.rs` | Verificación global de integridad. |

### 3.4 Estado global y sesión

`Pos` contiene:

```rust
pub struct Pos {
    conn: Mutex<Connection>,                 // SQLite (se recupera de pánicos con into_inner)
    session: Mutex<Option<User>>,            // solo el usuario en memoria
    backup_dir: Option<PathBuf>,
    pub(crate) login_guard: Mutex<LoginGuard>,
}
```

`Pos::user()` consulta la BD en **cada operación**: si el usuario fue desactivado, borrado o cambió de rol, la sesión se limpia y la operación falla con `Unauthenticated`. Por eso una restauración de respaldo cierra la sesión: el estado anterior deja de ser válido.

`LoginGuard` lleva `max_fails = 5` y `lock = 30 s`. Vive **solo en memoria**: reiniciar la aplicación reinicia el contador.

---

## 4. Estructura del repositorio

``` txt
vyra-tauri/
├── index.html                     # HTML raíz, monta #root
├── package.json                   # scripts y dependencias del frontend
├── pnpm-lock.yaml                # único lockfile (pnpm)
├── pnpm-workspace.yaml            # allowBuilds: esbuild
├── tsconfig.json                  # ES2020, bundler, strict, noEmit
├── vite.config.ts                 # puerto 1420, plugin React, ignora src-tauri
├── README.md                      # resumen ejecutivo del proyecto
├── DOCUMENTACION.md               # este documento
├── scripts/
│   ├── run-tests.sh               # núcleo + jornada sin red + typecheck
│   └── test-offline.sh            # jornada dentro de un namespace de red vacío
├── .github/workflows/release.yml  # publicación de releases en Windows
└── src/
    ├── main.tsx                   # punto de entrada React
    ├── App.tsx                    # Gate + Shell + navegación + cambio de contraseña
    ├── context.tsx                # AppProvider: fase, usuario, ajustes, toasts, money()
    ├── api.ts                     # 46 wrappers de invoke
    ├── types.ts                   # 29 tipos TypeScript
    ├── app/                       # Sidebar, PasswordModal, nav, usePasswordModal
    ├── components/                # index.ts, Ticket.tsx y ui/ (Modal, Field, Table…)
    ├── lib/                       # money, format, errors, id, print
    ├── styles/                    # tokens, layout, pos, ticket, print, responsive…
    └── pages/
        ├── Auth/                  # login, setup inicial, restaurar respaldo
        ├── Sales/                 # punto de venta
        ├── Products/              # catálogo y categorías
        ├── Inventory/             # existencias y movimientos
        ├── Customers/             # clientes
        ├── Cash/                  # apertura, movimientos y corte
        ├── History/               # historial y cancelación
        ├── Reports/               # dashboard y reportes
        ├── Settings/              # ajustes del negocio
        └── System/                # verificación, usuarios, respaldos, perfil, bitácora
└── src-tauri/
    ├── tauri.conf.json            # ventana 1280×800, CSP, bundle
    ├── build.rs                   # tauri_build::build()
    ├── Cargo.toml                 # workspace + perfil de release
    ├── capabilities/default.json  # core, dialog, updater y process
    ├── src/
    │   ├── main.rs                # windows_subsystem + run()
    │   ├── raw_print.rs           # spooler de Windows en modo RAW (ESC/POS)
    │   └── lib.rs                 # API REAL: 50 comandos + generate_handler!
    └── vyra-core/
        ├── Cargo.toml
        ├── src/                   # 18 módulos (ver §3.3)
        └── tests/                 # 9 targets activos + common/
```

---

## 5. Instalación, ejecución y empaquetado

### 5.1 Comandos

```bash
# Instalar dependencias
pnpm install --frozen-lockfile

# Desarrollo (Vite + Tauri)
pnpm tauri dev

# Generar instalador
pnpm tauri build

# Solo frontend
pnpm dev              # http://localhost:1420
pnpm build            # tsc && vite build → dist/
pnpm preview

# Pruebas
./scripts/run-tests.sh
cd src-tauri && cargo test -p vyra-core
```

### 5.2 Primer arranque

1. Se crea el directorio de datos de la aplicación.
2. Se abre (o migra) `pos.db` y se inicializa la sesión vacía.
3. `needs_setup()` devuelve `true` → pantalla de configuración inicial.
4. Se crea el primer **administrador** (usuario, nombre y contraseña ≥ 8 caracteres) **o** se restaura un respaldo desde esa misma pantalla.
5. Tras iniciar sesión, se muestra la pantalla de venta. Para cobrar, antes hay que **abrir la caja**.

### 5.3 Ubicación de los datos

Tauri resuelve `app.path().app_data_dir()`:

| Elemento | Ruta |
| --- | --- |
| Base de datos | `<app_data_dir>/pos.db` |
| Respaldos automáticos | `<app_data_dir>/backups/pos-auto-YYYYMMDD-HHMMSS.db` |
| Copia previa a migración | `<app_data_dir>/pos.db.premigracion-vN` |
| Copia previa a restauración | `<app_data_dir>/backups/pos-prerestore-YYYYMMDD-HHMMSS.db` |
| Copia temporal de restauración | junto al respaldo origen: `pos-restore-<pid>-<nanos>.db` |

En **Windows**: `%APPDATA%\com.vyra.pos\` (`pos.db` y `backups\`).

El `.gitignore` excluye `node_modules`, `dist`, `src-tauri/target`, `src-tauri/gen` y `*.db`.

### 5.4 Configuración de la ventana y CSP

`src-tauri/tauri.conf.json`:

- Producto `VYRA`, versión `0.1.0`, identificador `com.vyra.pos`.
- Ventana `main`: 1280×800, mínimo 1024×640, título «VYRA».
- CSP de producción:

``` txt
default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline';
img-src 'self' data:; connect-src ipc: http://ipc.localhost
```

- CSP de desarrollo añade `ws://localhost:1420 http://localhost:1420` y `unsafe-inline/unsafe-eval` para HMR.
- `beforeDevCommand: pnpm dev`, `beforeBuildCommand: pnpm build`, `frontendDist: ../dist`.
- Bundle: `targets: "all"`, iconos en `src-tauri/icons/`.

Capacidades (`capabilities/default.json`): `core:default`, `dialog:default`, `updater:default` y `process:default` para la ventana `main`. El plugin del actualizador está compilado, pero la interfaz solo lo llama cuando el administrador activa las actualizaciones (preferencia local `vyra.updates.mode`, por defecto `off`). No hay permisos de filesystem, shell ni HTTP.

---

## 6. Modelo de datos

### 6.1 Convenciones

- **Dinero**: `INTEGER` en centavos (`$25.99 → 2599`). Límite `MAX_MONEY = 99_999_999_999` centavos (999 999 999.99 por importe y por efectivo en caja).
- **Cantidades físicas** (`quantity`, `stock`, `min_stock`, `tax_rate`): `REAL`, redondeadas a 2 decimales con `round_qty`. `MAX_QTY = 1_000_000` por partida.
- **Redondeo**: mitad **hacia afuera de cero** (`0.5 c → 1 c`, `−0.5 c → −1 c`). El reparto de descuentos usa `i128` y garantiza que la suma de partes sea exactamente el descuento.
- **Fechas**: `datetime('now','localtime')` de SQLite; hora local de la máquina. Filtros de historial usan `YYYY-MM-DD`.
- **Pragmas**: `journal_mode = WAL`, `synchronous = FULL`, `foreign_keys = ON`, `busy_timeout = 5000`.
- **Versión vigente**: `SCHEMA_VERSION = 2` (`PRAGMA user_version`).

### 6.2 Tablas

| Tabla | Columnas y restricciones clave |
| --- | --- |
| `users` | `id PK`, `username UNIQUE COLLATE NOCASE`, `display_name`, `password_hash` (Argon2), `role CHECK('admin','cashier')`, `active DEFAULT 1`, `created_at`. |
| `categories` | `id PK`, `name UNIQUE NOT NULL`. |
| `products` | `id PK`, `sku UNIQUE`, `barcode UNIQUE`, `name`, `category_id FK → categories ON DELETE SET NULL`, `price/cost INTEGER`, `stock/min_stock REAL`, `tax_rate REAL DEFAULT 16`, `track_stock DEFAULT 1`, `active DEFAULT 1`. |
| `customers` | `id PK`, `name`, `phone`, `email`, `address`, `created_at`. |
| `cash_sessions` | `id PK`, `opened_at`, `closed_at`, `opened_by`/`closed_by FK → users`, `opening_amount`, `closing_amount`, `expected_amount`, `difference`, `status CHECK('open','closed')`, `note`. **Índice parcial único** `idx_one_open_session ... WHERE status='open'`. |
| `cash_movements` | `id PK`, `session_id FK`, `user_id FK`, `kind CHECK('in','out')`, `amount INTEGER CHECK(amount > 0)`, `reason NOT NULL`. |
| `sales` | `id PK`, `folio`, **`client_token UNIQUE`** (idempotencia), `customer_id FK ON DELETE SET NULL`, `user_id FK`, `subtotal`, `discount`, `tax`, `total`, `payment_method`, `amount_paid`, `change_amount`, `status CHECK('completed','cancelled')`, `cash_session_id FK`, `note`, `created_at`. |
| `sale_items` | `id PK`, `sale_id FK ON DELETE CASCADE`, `product_id FK ON DELETE SET NULL`, `name`, `quantity`, `unit_price`, `unit_cost`, `discount`, `tax_rate`, `total`, `tracked`. Guarda un **snapshot** del producto. |
| `payments` | `id PK`, `sale_id FK ON DELETE CASCADE`, `method CHECK('cash','card','transfer')`, `amount`, `tendered`, `change_amount`. |
| `stock_movements` | `id PK`, `product_id FK`, `user_id FK`, `sale_id FK`, `kind` (`initial`, `purchase`, `waste`, `adjustment`, `sale`, `return`), `quantity` con signo, `note`, `created_at`. Es el **kardex**. |
| `print_jobs` | `id PK`, `sale_id FK ON DELETE CASCADE`, `user_id FK`, `status CHECK('ok','error')`, `error`, `created_at`. |
| `audit_log` | `id PK`, `user_id`, `username`, `action`, `detail`, `created_at`. |
| `schema_migrations` | `version PK`, `name`, `applied_at`, `notes`. |
| `settings` | `key PK`, `value NOT NULL`. |

**Índices de rendimiento:** `idx_sales_created`, `idx_sales_session`, `idx_sales_user`, `idx_items_sale`, `idx_payments_sale`, `idx_stockmov_prod`, `idx_stockmov_sale`, `idx_products_name`, más el índice único de `client_token` y el parcial de caja abierta.

**Ajustes iniciales** (`settings`):

| Clave | Valor |
| --- | --- |
| `business_name` | `Mi Negocio` |
| `business_address` / `business_phone` | `''` |
| `currency` | `MXN` |
| `default_tax` | `16` |
| `ticket_footer` | `¡Gracias por su compra!` |
| `cashier_max_discount_pct` | `10` |
| `printer_name` | `''` |

Solo se aceptan esas 8 claves; `default_tax` y `cashier_max_discount_pct` deben estar entre 0 y 100. `printer_name` es el nombre exacto de la impresora térmica en Windows (vacío = usar el diálogo del sistema).

### 6.3 Migraciones

``` txt
BD inexistente / sin user_version
        │
        ▼
   v1: usuarios, pagos, bitácora, idempotencia, columnas nuevas
       (importes aún REAL en pesos)
        │
        ▼
   v2: importes convertidos a INTEGER centavos   ← VERSIÓN ACTUAL
```

- Al abrir, `migrate()` es **idempotente**: reinicia donde corresponda y registra cada paso en `schema_migrations`.
- Si `user_version > 2`, la app se niega a abrirla: «La base de datos pertenece a una versión más nueva de la aplicación».
- Antes de migrar se crea una copia verificada `pos.db.premigracion-vN` con `VACUUM INTO`; se comprueba `integrity_check = ok` y el número de filas de cada tabla. Si falla, se aborta sin tocar la original.
- **v1** agrega 9 columnas, crea tablas/índices faltantes, cierra automáticamente las cajas abiertas sobrantes (deja la más reciente), reconstruye `payments` desde los campos de pago de `sales`, marca `sale_items.tracked`, infiere `sale_id` en el kardex desde la nota del movimiento y calcula la diferencia de arqueos.
- **v2** reconstruye 6 tablas monetarias: copia los datos con `CAST(ROUND(col*100) AS INTEGER)`, conserva `sqlite_sequence` y verifica que el número de filas y las sumas en centavos sean idénticos; anota cuántos valores tenían fracción de centavo.
- Todo ocurre dentro de una transacción: si algo falla, se hacen rollback y `PRAGMA`s, con un mensaje que indica que no se modificó nada y dónde quedó la copia.

---

## 7. API: comandos Tauri y capa frontend

### 7.1 Convención

El frontend llama a `invoke("nombre_comando", { ... })` desde `src/api.ts`. Los argumentos JS en `camelCase` se mapean a parámetros Rust en `snake_case` gracias a `serde(rename_all = "camelCase")` en los DTOs. Los errores de Rust llegan como **texto plano** (`Error` implementa `Serialize` como string).

Hay **50 comandos**, definidos y registrados en `src-tauri/src/lib.rs` mediante `generate_handler!`. Todos son `#[tauri::command(async)]` salvo `current_user`, que es síncrono.

### 7.2 Sesión y usuarios

| Comando Tauri | Wrapper `api.ts` | Parámetros | Retorno |
| --- | --- | --- | --- |
| `needs_setup` | `needsSetup()` | — | `boolean` |
| `setup_first_admin` | `setupFirstAdmin(username, displayName, password)` | usuario, nombre, contraseña | `User` |
| `login` | `login(username, password)` | credenciales | `User` |
| `logout` | `logout()` | — | `void` |
| `current_user` | `currentUser()` | — | `User \| null` |
| `list_users` | `listUsers()` | — | `User[]` (admin) |
| `save_user` | `saveUser(input)` | `UserInput` | `number` (id) |
| `change_password` | `changePassword(oldPassword, newPassword)` | `old`, `new` | `void` |
| `reset_admin_password` | `resetAdminPassword(username, newPassword, confirm)` | usuario, nueva contraseña, frase `RESTABLECER` | `void` (sin sesión) |

### 7.3 Catálogo, clientes e inventario

| Comando | Wrapper | Parámetros | Retorno |
| --- | --- | --- | --- |
| `list_categories` | `listCategories()` | — | `Category[]` |
| `save_category` | `saveCategory(name)` | nombre | `number` |
| `delete_category` | `deleteCategory(id)` | id | `void` |
| `list_products` | `listProducts(search?, includeInactive = false)` | búsqueda, incluir inactivos | `Product[]` |
| `get_product_by_code` | `getProductByCode(code)` | SKU o código de barras | `Product \| null` |
| `save_product` | `saveProduct(input)` | `ProductInput` | `number` |
| `delete_product` | `deleteProduct(id)` | id (baja lógica) | `void` |
| `preview_catalog_import` | `previewCatalogImport(path)` | ruta CSV/XLSX | `CatalogImportPreview` (sin escribir) |
| `import_catalog_from` | `importCatalogFrom(path, updateStock)` | ruta, pisar existencias | `CatalogImportReport` |
| `export_catalog_to` | `exportCatalogTo(path)` | ruta `.xlsx` o `.csv` | `number` (productos) |
| `write_catalog_template` | `writeCatalogTemplate(path)` | ruta `.xlsx` o `.csv` | `void` |
| `list_customers` | `listCustomers(search?)` | búsqueda | `Customer[]` |
| `save_customer` | `saveCustomer(input)` | `CustomerInput` | `number` |
| `delete_customer` | `deleteCustomer(id)` | id | `void` |
| `adjust_stock` | `adjustStock(productId, quantity, kind, note)` | `product_id`, cantidad, tipo, nota | `void` |
| `list_stock_movements` | `listStockMovements(productId?, limit = 200)` | filtros | `StockMovement[]` |

### 7.4 Ventas e impresión

| Comando | Wrapper | Parámetros | Retorno |
| --- | --- | --- | --- |
| `create_sale` | `createSale(input)` | `SaleInput` con `clientToken` | `SaleDetail` |
| `list_sales` | `listSales(from?, to?, limit = 300)` | fechas `YYYY-MM-DD` | `Sale[]` |
| `get_sale` | `getSale(id)` | id | `SaleDetail` |
| `cancel_sale` | `cancelSale(id, reason)` | id, motivo | `void` |
| `render_ticket` | `renderTicket(saleId)` | id | `string` (40 columnas) |
| `print_escpos` | `printEscpos(saleId, printerName)` | id, nombre de impresora | `PrintJob \| null` (`null` = impreso sin registrar) |
| `record_print` | `recordPrint(saleId, error)` | `saleId`, `ok`, `error` | `PrintJob` |
| `list_print_jobs` | `listPrintJobs(saleId)` | id | `PrintJob[]` |

> La UI muestra el ticket en React (`components/Ticket.tsx`). Si hay `printer_name` configurado, `printSale` llama a `print_escpos`: Rust convierte `render_ticket` a ESC/POS (CP437) y lo envía en modo RAW al spooler de Windows. Si no hay nombre o el envío falla, cae a `window.print()` y anota el resultado con `record_print`.

### 7.5 Caja, reportes y sistema

| Comando | Wrapper | Parámetros | Retorno |
| --- | --- | --- | --- |
| `get_cash_session` | `getCashSession()` | — | `CashSession \| null` |
| `open_cash` | `openCash(openingAmount)` | fondo inicial en centavos | `CashSession` |
| `cash_summary` | `cashSummary(sessionId)` | id de sesión | `CashSummary` |
| `add_cash_movement` | `addCashMovement(kind, amount, reason)` | `in`/`out`, centavos, motivo | `void` |
| `close_cash` | `closeCash(counted, note)` | contado, observación | `CashSummary` |
| `list_cash_sessions` | `listCashSessions(limit = 50)` | límite | `CashSession[]` |
| `get_dashboard` | `getDashboard()` | — | `Dashboard` |
| `get_report` | `getReport(days)` | 7/30/90 en la UI | `Report` |
| `get_settings` | `getSettings()` | — | `Settings` |
| `save_settings` | `saveSettings(values)` | mapa clave→texto | `void` |
| `verify_integrity` | `verifyIntegrity()` | — | `VerifyReport` |
| `list_audit` | `listAudit(limit = 300)` | límite | `AuditEntry[]` |
| `create_backup` | `createBackup(path)` | ruta elegida | `void` |
| `list_backups` | `listBackups()` | — | `BackupFile[]` |
| `restore_backup` | `restoreBackup(path)` | ruta | `void` |
| `export_profile_to` | `exportProfileTo(path)` | ruta JSON | `void` |
| `import_profile_from` | `importProfileFrom(path)` | ruta JSON | `ImportReport` |

Los diálogos nativos (`open`/`save`) se usan directamente desde `pages/Auth.tsx`, `pages/System.tsx` y `pages/Products/useCatalogIO.ts` con `@tauri-apps/plugin-dialog`.

### 7.6 Tipos de datos

`src/types.ts` define 29 declaraciones. Las más importantes:

| Tipo TS | Contraparte Rust | Campos destacados |
| --- | --- | --- |
| `User` / `UserInput` | `User` / `UserInput` | `id`, `username`, `displayName`, `role`, `active`, `password?` |
| `Product` / `ProductInput` | `Product` / `ProductInput` | `sku`, `barcode`, `name`, `categoryId`, `price`, `cost`, `stock`, `minStock`, `taxRate`, `trackStock`, `active` |
| `Category` / `Customer` | iguales | — |
| `SaleItemInput` | `SaleItemInput` | `productId`, `quantity`, `unitPrice`, `discount` |
| `SaleInput` | `SaleInput` | `clientToken`, `customerId`, `items`, `discount`, `paymentMethod`, `amountPaid`, `note` |
| `Sale` / `SaleDetail` | `Sale` / `SaleDetail` | `folio`, totales, pago, `status`, `items`, `payments`, `replayed` |
| `CashSession` / `CashSummary` | iguales | `openingAmount`, `expected`, `difference`, `movements` |
| `Dashboard` / `Report` | iguales | totales, `byDay`, `topProducts`, `byPayment` |
| `AuditEntry` | `AuditEntry` | `title`, `summary`, `level`, `category` calculados en Rust |
| `VerifyReport` / `ImportReport` | iguales | `ok`, `issues`; contadores de importación |
| `Settings` | `SettingsMap` | `Record<string, string>` |

**Regla de oro:** todo campo de dinero es un entero en centavos; `quantity`, `stock` y `taxRate` no lo son.

---

## 8. Flujos de negocio

### 8.1 Arranque y autenticación

``` txt
main.tsx → App → AppProvider → boot()
  ├─ needsSetup() = true  → fase "setup"  → crear administrador o restaurar respaldo
  │     └─ setupFirstAdmin() / restoreBackup() → signedIn() → fase "ready"
  └─ needsSetup() = false → currentUser()
        ├─ usuario  → recargar ajustes → fase "ready" → Shell (pantalla "Venta")
        └─ null     → fase "login" → login() → signedIn() → Shell
Cerrar sesión → logout() → usuario null → fase "login"
```

`Gate` decide por la presencia de `user`, no por la fase; durante `loading` se muestra «Cargando…».

**Bloqueo de login:** 5 fallos consecutivos para el mismo usuario (incluso nombres inexistentes, para evitar *user enumeration*) bloquean 30 segundos. Ni la contraseña correcta funciona durante el bloqueo. Un acceso correcto reinicia el contador. Cada bloqueo queda en la bitácora como `login.lockout`. El restablecimiento del administrador borra el bloqueo de ese usuario: la contraseña es otra.

### 8.2 Productos e inventario inicial

`save_product` valida nombre, precios en rango, stock ≥ 0 y `tax_rate` 0–100. Al crear:

- Si `track_stock` es falso, el stock se fija en 0 (servicio).
- Si el stock inicial es > 0, se inserta un movimiento `kind = 'initial'` con nota «Inventario inicial».

Al editar, el `UPDATE` **no incluye `stock`**: los cambios de existencias se hacen siempre desde `Inventario` con `adjust_stock`, para conservar el kardex. `delete_product` es una baja lógica (`active = 0`) que conserva el historial de ventas.

Ajustes permitidos: `purchase` (suma), `waste` (resta), `adjustment` (usa el signo de la cantidad). Nunca puede quedar stock negativo.

### 8.3 Apertura de caja

- `open_cash(opening_amount)` valida `0..MAX_MONEY`.
- Solo puede haber **una** sesión abierta: se comprueba en Rust y se garantiza con el índice parcial único en SQLite.
- Un cajero puede abrir su propia caja; el administrador ve todas.

### 8.4 Registro de una venta (flujo crítico)

``` txt
create_sale(SaleInput)
 1. Validar token no vacío, carrito, método (cash|card|transfer), importes en rango.
 2. BEGIN IMMEDIATE.
 3. Si client_token ya existe → devolver venta original con replayed = true.  (idempotencia)
 4. Exigir caja abierta.
 5. Por cada línea:
      · leer producto activo desde BD (el precio del cliente solo lo acepta un admin);
      · descuento por línea solo para admin;
      · line_total = mul_qty(precio, cantidad) − descuento;
      · guardar snapshot: nombre, costo, tasa, tracked.
 6. Agrupar líneas repetidas y verificar stock disponible (candado en la UPDATE).
 7. Repartir el descuento global con money::allocate (suma exacta).
      · cajero: límite cashier_max_discount_pct desde settings; admin: sin límite.
    Impuesto INCLUIDO en el precio: tax_included(neto, tasa) por línea.
      · subtotal = total − impuesto.
 8. Pago:
      · efectivo exige amount_paid ≥ total → change = pagado − total;
      · tarjeta/transferencia → tendered = total, change = 0.
 9. Insertar cabecera con folio "V-{id:06}", user_id, cash_session_id.
10. Insertar partidas. [Fault::AfterItems]
11. UPDATE products SET stock = stock − qty WHERE stock ≥ qty − ε;
    insertar movimiento 'sale' (cantidad negativa). [Fault::AfterStock]
12. Insertar payments, escribir auditoría sale.create.
    [Fault::PanicBeforeCommit] [Fault::AbortBeforeCommit]
13. COMMIT → SaleDetail.
```

**Garantía:** si falla cualquier paso —o el proceso muere abruptamente— no queda ni venta, ni partidas, ni pago, ni movimiento de stock. Las pruebas `t2`/`t2b` inyectan fallos, pánicos y `abort()` para demostrarlo.

**Idempotencia:** `sales.client_token` es `UNIQUE`. Reenviar el mismo token devuelve la venta existente con `replayed = true`; en la UI se avisa con un toast. El frontend genera el token con `crypto.randomUUID()` (o fallback) y lo renueva al cambiar el contenido de la venta. La prueba `t3` lo valida incluso con 8 hilos simultáneos.

### 8.5 Impresión

1. La UI muestra el ticket en un modal. Si **Ajustes → Impresora térmica** tiene un nombre, `printSale` llama a `print_escpos(saleId, printerName)`.
2. `print_escpos` valida la venta y su permiso, renderiza el ticket de 40 columnas, lo codifica a CP437 con transliteración de acentos y le antepone los comandos ESC/POS de inicialización, página de códigos y corte.
3. Rust abre la impresora con `OpenPrinterW`, inicia un documento `RAW` y escribe los bytes con `WritePrinter`; al terminar cierra página y documento. El resultado queda en `print_jobs` mediante `record_print`.
4. Si el ticket salió pero no se pudo anotar en `print_jobs`, `print_escpos` devuelve `null` y la UI **no** reintenta: el papel ya salió y un fallback lo duplicaría.
5. Si no hay impresora configurada o el envío RAW falla, la UI avisa y cae a `window.print()`; el CSS `@media print` oculta todo salvo `.print-area` y aplica un ancho de 80 mm.
6. En cualquier caso, **la venta ya quedó registrada y no se modifica**. `print_sale` y `print_sale_escpos` (inyección de impresora con `catch_unwind`) siguen disponibles en el núcleo para pruebas.

### 8.6 Cierre de caja

- `cash_summary` calcula:

  ``` rs
  expected = opening_amount + ventas_efectivo + entradas − retiros
  ```
  
  con `checked_add`/`checked_sub`; si desborda `MAX_MONEY`, se reporta error.
- `close_cash(counted, note)` guarda contado, esperado y `difference = counted − expected`.
- Si hay diferencia y la observación está vacía → error y la caja **sigue abierta**.
- Tras el `commit` se intenta un **respaldo automático** (`pos-auto-*`), que se ignora si falla (best effort). Se conservan los 14 más recientes.
- Una caja cerrada bloquea nuevas ventas, movimientos, segundo cierre y cancelaciones de sus ventas.

### 8.7 Cancelación de ventas

Solo administrador:

- Devuelve al stock las líneas con `product_id` y `tracked = 1`, con movimiento `kind = 'return'` y nota «Cancelación {folio}».
- Marca `status = 'cancelled'` y escribe auditoría `sale.cancel` con el motivo opcional.
- **Solo se permite mientras la caja de la venta siga abierta.**

### 8.8 Reportes y dashboard

- `get_dashboard`: totales de hoy y del mes, número de tickets de hoy, productos bajo mínimo y valor del inventario (`suma de mul_qty(costo, stock)` por producto).
- `get_report(days)`: totales, ticket promedio, impuestos, descuentos, **utilidad estimada** (por línea: `neto = total − impuesto`; `neto − costo`), serie diaria (rellena días sin ventas con 0), top 10 de productos y desglose por método de pago. `days` se limita a 1–366.
- Todo usa hora local; la cancelación de ventas no cuenta para los totales.

### 8.9 Bitácora

Cada evento relevante se guarda con `action` y `detail`. `list_audit` genera al vuelo `title`, `summary`, `level` (`info`/`ok`/`warn`/`alert`) y `category` (Sesión, Ventas, Caja, Inventario, Catálogo, Clientes, Sistema, Usuarios) mediante `describe()`. Por eso los registros antiguos se siguen mostrando en lenguaje claro, con importes formateados con la moneda configurada. La UI añade búsqueda, filtro por área, «Solo lo importante» y «Datos técnicos».

### 8.10 Respaldos y restauración

- `create_backup(dest)`: `VACUUM INTO` genera **un único archivo** (sin `-wal`/`-shm`), se valida y se auditoría.
- `auto_backup()`: al cerrar caja, con rotación a 14 archivos.
- `restore_backup(src)`:
  1. Valida que sea SQLite íntegro, con las 13 tablas requeridas y versión ≤ 2.
  2. Guarda `pos-prerestore-YYYYMMDD-HHMMSS.db` si no es instalación nueva.
  3. Copia el respaldo a un archivo temporal, **lo migra y verifica allí**.
  4. Vuelca la copia preparada sobre la BD activa de forma atómica.
  5. Escribe la auditoría y **cierra la sesión**: hay que iniciar sesión de nuevo.
  6. `StagedFile::drop` limpia siempre los archivos temporales.

Si algo falla, la BD actual y la sesión quedan intactas. En la pantalla inicial (sin usuarios) se puede restaurar sin sesión.

### 8.11 Perfiles

- `export_profile`: JSON con 8 ajustes, categorías, productos **activos** y clientes. **No incluye usuarios, contraseñas ni ventas.**
- `import_profile`: **fusión** en una transacción. Acepta versiones 1 (decimales) y 2 (centavos); ignora claves desconocidas. Empareja productos por SKU → código de barras → nombre (solo si no tiene SKU ni código). Actualiza precio, costo, mínimo, impuesto y categoría; rellena SKU/código solo si estaban vacíos; **nunca pisa las existencias**. Los productos nuevos crean movimiento `initial`. Devuelve contadores de altas/actualizaciones.

### 8.12 Verificación de integridad

`verify_integrity` (solo admin) recalcula y compara:

1. `PRAGMA integrity_check` y `foreign_key_check`.
2. Stock = `SUM(stock_movements.quantity)` para productos con control, sin stock negativo.
3. Por venta: suma de partidas − descuento = total; subtotal + impuesto = total; exactamente un pago; importes y cambio coherentes; vinculación con caja; movimientos netos = −unidades (completada) o 0 (cancelada).
4. Por caja cerrada: esperado = fondo + efectivo + entradas − retiros; contado − esperado = diferencia.

Devuelve `VerifyReport { ok, checkedProducts, checkedSales, checkedSessions, issues }`. Las pruebas `integrity_extras.rs` corrompen la BD a propósito para confirmar que detecta cada tipo de descuadre.

### 8.13 Importación y exportación de inventario (CSV/Excel)

La página **Productos → Importar / Exportar** trabaja con `inventory_io.rs` (solo admin):

- **Lectura:** `.csv`, `.xlsx`, `.xlsm`, `.xls` y `.ods`. En CSV se detecta el delimitador (`;`, `,`, tabulador o `|`) y la codificación (BOM UTF-8/UTF-16, UTF-8 estricto y reserva Windows-1252). En Excel se lee la primera hoja.
- **Columnas:** se reconocen encabezados en español e inglés sin distinguir acentos ni mayúsculas (`Nombre`, `SKU`, `Código de barras`, `Categoría`, `Precio`, `Costo`, `Existencia`, `Stock mínimo`, `Impuesto`…). Las columnas desconocidas se informan como ignoradas.
- **Vista previa (`preview_catalog_import`):** no escribe nada. Devuelve formato, encabezados, columnas ignoradas, total de filas, altas/actualizaciones previstas, una muestra y los errores por fila (número y motivo). La UI **bloquea Importar** mientras haya un solo error o no haya productos.
- **Validación:** precio obligatorio al crear, importes y existencias dentro de los topes de `money.rs`, impuesto 0–100. Los SKU o códigos de barras repetidos dentro del archivo y los conflictos entre filas se marcan como error.
- **Aplicación (`import_catalog_from`):** todo o nada en una transacción, con la misma fusión que `import_profile` (SKU → código de barras → nombre solo si la fila no trae ninguno de los dos). Actualiza datos sin tocar existencias salvo que se marque **«También actualizar las existencias»**. Entonces inserta un movimiento `adjustment` por la diferencia, de modo que el kardex sigue cuadrando; los productos nuevos con stock crean movimiento `initial`. Un fallo deja el catálogo y el kardex intactos.
- **Exportación (`export_catalog_to`) y plantilla (`write_catalog_template`):** `.xlsx` real con números y encabezados en negrita, o CSV en UTF-8 con BOM y `;` (se abre bien en Excel en español). La plantilla XLSX añade una hoja **Instrucciones** con las columnas aceptadas.

No se importan imágenes, variantes, recetas ni compras por proveedor: eso sigue siendo captura manual o ajuste desde **Inventario**.

---

## 9. Roles y permisos

### 9.1 Matriz

| Operación | Sin sesión | Cajero | Administrador |
| --- | :---: | :---: | :---: |
| `needs_setup`, `login`, `setup_first_admin` (solo si no hay usuarios) | ✅ | ✅ | ✅ |
| `logout`, `current_user`, `change_password` | — | ✅ | ✅ |
| Listar productos, categorías, clientes, ajustes | — | ✅ | ✅ |
| `get_product_by_code`, `save_customer` | — | ✅ | ✅ |
| `create_sale` (precios fijos, descuento ≤ límite) | — | ✅ | ✅ |
| `open_cash`, `add_cash_movement` | — | ✅ | ✅ |
| `cash_summary`, `close_cash` de **su** caja | — | ✅ | ✅ (todas) |
| Ver **sus** ventas, ticket e intentos de impresión | — | ✅ | ✅ (todas) |
| Categorías, productos, `adjust_stock`, kardex | — | — | ✅ |
| Baja de clientes, cancelación de ventas | — | — | ✅ |
| Usuarios, reportes, dashboard, ajustes, bitácora | — | — | ✅ |
| `verify_integrity`, respaldos, restauración, perfiles | — | — | ✅ |
| `restore_backup` en instalación nueva | ✅ | ✅ | ✅ |

### 9.2 Reglas especiales

- **El estado real manda:** desactivar a un usuario cierra su sesión en la siguiente operación; bajar de rol surte efecto inmediato; un usuario borrado deja de operar.
- **Último administrador:** no se puede degradar ni desactivar al último admin activo.
- **Cajero no puede:** cambiar precios ni aplicar descuentos por línea, superar `cashier_max_discount_pct`, cerrar la caja de otro, ver ventas ajenas, restaurar respaldos, exportar/importar perfiles, ni siquiera autodesignarse administrador.
- **Frontend:** `isAdmin` controla 5 entradas del menú, el borrado de clientes y el botón de cancelación. El límite de descuento **no** se comprueba en la UI: se valida en Rust.
- `Role::parse` trata cualquier valor desconocido como `Cashier` (*fail-safe*).

---

## 10. Seguridad e integridad

| Mecanismo | Detalle |
| --- | --- |
| CSP | Solo recursos propios; `connect-src ipc:`; sin CDN, fuentes ni scripts externos. |
| Capacidades Tauri | `core:default` + `dialog:default` únicamente; sin filesystem, shell ni HTTP. |
| Contraseñas | Argon2 con salt aleatorio `OsRng`; nunca se guardan en claro. Mínimo 8 caracteres. |
| Bloqueo de login | 5 fallos → 30 s, también para usuarios inexistentes; se registra en bitácora. En memoria. |
| Sesión | Solo `id` en memoria; se recarga desde BD en cada operación. Se limpia al restaurar. |
| Permisos | Validados en `Pos::admin()` / comprobaciones de propiedad en Rust. |
| Idempotencia | `client_token UNIQUE` evita cobros duplicados, incluso concurrentes. |
| Atomicidad | Transacciones `Immediate` + `synchronous = FULL`. |
| Respaldo | `VACUUM INTO`, validación previa, migración en staged file, copia `prerestore`. |
| Auditoría | Bitácora inmutable por diseño (solo inserciones), legible incluso tras migraciones. |
| Verificación | `verify_integrity` detecta corrupción externa de la BD. |
| Sin red | Prueba `t8b` escanea dependencias y código buscando `fetch`, `WebSocket`, `http(s)://`, etc. La única excepción es el plugin de actualizaciones (`tauri-plugin-updater`), apagado por defecto en tiempo de ejecución. |

---

## 11. Interfaz de usuario

### 11.1 Estructura general

- **Sin router**: la navegación es `useState<PageKey>("sales")` en `App.tsx`.
- `NAV` tiene 9 entradas: Venta, Caja, Historial, Clientes (todos) y Productos, Inventario, Reportes, Sistema, Ajustes (solo admin).
- Cada página se monta con `key={page}` para recargar sus datos al entrar.
- `AppProvider` expone `phase`, `user`, `isAdmin`, `settings`, `reloadSettings()`, `money()`, `toast()`, `boot()`, `signedIn()`, `signOut()`/`logout`.
- `money(n)` formatea centavos con `Intl.NumberFormat("es-MX", { style: "currency", currency: settings.currency || "MXN" })`.
- Toasts: 2,5 s para éxito, 6 s para error. `useApp()` fuera del provider lanza un error explícito.

### 11.2 Pantallas

| Pantalla | Funcionalidad | Comandos principales |
| --- | --- | --- |
| **Auth** | Login; configuración del primer administrador; restaurar respaldo desde el primer arranque. | `login`, `setup_first_admin`, `restore_backup` |
| **Sales** | Buscador/lector de código, rejilla de productos, carrito con cantidades, cliente, descuento, métodos de pago, «Recibido» con billetes rápidos, cambio, cobro y ticket. Exige caja abierta. | `list_products`, `get_product_by_code`, `create_sale`, `record_print` |
| **Products** | Alta/edición, baja lógica, categorías, margen, «Ver inactivos». Stock inicial solo al crear. | `save_product`, `delete_product`, `save_category` |
| **Inventory** | Existencias, bajo mínimo, valor de inventario y pestaña de movimientos (kardex) con ajustes. | `adjust_stock`, `list_stock_movements` |
| **Customers** | Alta/edición, borrado (admin), total gastado por cliente. | `save_customer`, `delete_customer` |
| **Cash** | Apertura, entradas/retiros, resumen en vivo, diferencia «faltante/sobrante», cierre con observación e historial de cortes. | `open_cash`, `cash_summary`, `add_cash_movement`, `close_cash` |
| **History** | Filtro por fechas, total de ventas completadas, detalle con ticket y cancelación (admin, caja abierta). | `list_sales`, `get_sale`, `cancel_sale` |
| **Reports** | Dashboard y periodos de 7/30/90 días con gráfica de barras, top productos y desglose por pago. | `get_dashboard`, `get_report` |
| **Settings** | Nombre/dirección/teléfono, moneda, impuesto por defecto, límite de descuento de cajero, pie de ticket y nombre de la impresora térmica. | `get_settings`, `save_settings` |
| **System** | 6 pestañas: Verificación, Usuarios, Respaldos, Perfil del negocio, Actualizaciones y Bitácora. | `verify_integrity`, `list_users`, `save_user`, `create_backup`, `restore_backup`, `export_profile_to`, `import_profile_from`, `list_audit` |

### 11.3 Componentes y utilidades

- `Modal`: cierre con `Escape` o clic en el fondo; variante `wide`.
- `Field`, `Empty`.
- `Ticket`: encabezado del negocio, folio, fecha, cajero, cliente, aviso de cancelada, partidas, totales, pago, cambio y pie.
- `newToken()`: UUID para `clientToken` con tres niveles de fallback.
- `cents(texto)`: conversión textual a centavos con redondeo mitad-afuera de cero (evita decimales binarios). `centsToInput()` hace la inversa.
- `lineAmount()`, `fmtQty()`, `fmtDate()`, `today()` y etiquetas de rol/pago/movimiento.

### 11.4 Estilos

Tema oscuro con variables CSS (`--bg #0f1216`, `--panel #171b21`, `--accent #3ddc97`, `--danger #ff6b6b`, `--warn #ffb454`). Layout flex con sidebar de 190 px y contenido con scroll. Diseño *desktop-first*; único breakpoint a 1100 px. En impresión, `body * { visibility: hidden }` salvo `.print-area`, ancho 80 mm, `.no-print` oculto.

---

## 12. Pruebas

### 12.1 Suite activa

Cargo descubre automáticamente 11 archivos `.rs` directamente en `tests/` (72 pruebas) más 9 unitarias en `src/lib.rs`; en total **81 pruebas**:

| Archivo | Pruebas | Escenario |
| --- | ---: | --- |
| `src/lib.rs` | 9 | Unitarias de aritmética monetaria, utilidades internas y codificación ESC/POS (CP437, inicialización y corte). |
| `vital_flow.rs` | 1 | Flujo vital completo: producto, caja, venta, corte, historial y verificación. |
| `audit_text.rs` | 2 | Texto legible de la bitácora, también para registros antiguos. |
| `audit_regressions.rs` | 1 | Regresión de la bitácora: las acciones nuevas quedan registradas. |
| `migration.rs` | 4 | Migración de la BD real de la versión anterior sin pérdida; cajas duplicadas; formato irreconocible con rollback. |
| `migration_volume.rs` | 1 | 5 000 ventas migradas centavo por centavo con oráculo entero. |
| `money_cents.rs` | 14 | Centavos, límites, descuentos, arqueo, reportes, idempotencia, perfiles y migración monetaria. |
| `integrity_extras.rs` | 7 | El verificador detecta 9+ tipos de corrupción; unicidad de caja; validaciones; rotación de respaldos; persistencia. |
| `session_recovery.rs` | 9 | Sesión viva, bloqueo de login, restauración segura y migración al restaurar. |
| `admin_reset.rs` | 10 | Recuperación del administrador: contraseña nueva, frase de confirmación, cajeros y usuarios inactivos rechazados, bloqueo liberado y bitácora. |
| `required_tests.rs` | 12 | Nueve requisitos mínimos `t1`–`t9` más `t2b`, `t8b` y el proceso hijo de crash. |
| `catalog_io.rs` | 11 | CSV/Excel: acentos y coma decimal, delimitadores, Windows-1252, vista previa bloqueante, duplicados, fusión por SKU/código/nombre, kardex, exportación y plantilla, cajero denegado. |

### 12.2 Requisitos cubiertos

| Requisito | Prueba |
| --- | --- |
| La venta descuenta inventario | `t1_*` |
| Interrumpir la transacción no deja venta incompleta | `t2_*` (inyección de fallos + pánico), `t2b_*` (`abort()` y verificación de `SIGABRT`) |
| Cobrar dos veces no duplica | `t3_*` (secuencial y 8 hilos) |
| Cierre de caja y arqueo | `t4_*` |
| Restaurar en otra instalación | `t5_*` |
| Importar perfil sin perder productos | `t6_*` |
| Cajero no autorizado | `t7_*` (~30 operaciones prohibidas) |
| Jornada sin Internet | `t8_*` (150 ventas, dos usuarios, cancelación y reinicio) y `t8b_*` (análisis estático sin red) |
| Fallo de impresión no altera la venta | `t9_*` |
| Inventario CSV/Excel sin escrituras a medias | `catalog_io.rs` (11 pruebas) |

Además: `audit_text.rs`, `admin_reset.rs`, `migration.rs`, `migration_volume.rs`, `money_cents.rs`, `session_recovery.rs`, `vital_flow.rs` e `integrity_extras.rs` cubren presentación, recuperación de acceso, migraciones, dinero, sesión/recuperación, flujo vital y corrupción deliberada.

### 12.3 Técnicas empleadas

- Inyección de fallos (`Fault::{AfterItems, AfterStock, PanicBeforeCommit, AbortBeforeCommit}`) con `catch_unwind`.
- Muerte abrupta de un proceso hijo con `abort()`; se comprueba `SIGABRT` y que al reabrir no quede nada a medias.
- Concurrencia real con 8 hilos y `Arc` para idempotencia.
- Generadores lineales congruenciales para jornadas deterministas.
- Oráculos independientes en aritmética entera (5 000 ventas, centavo por centavo).
- Corrupción controlada desde una conexión SQLite paralela (`PRAGMA foreign_keys = OFF`).
- Análisis estático del código buscando dependencias y patrones de red.
- Comparación de estructuras serializadas a JSON (`mod erased`).
- Temporizadores reales para el bloqueo de login y limpieza de archivos temporales.
- Las pruebas se validaron con **mutaciones**: se sabotearon 12 puntos del código y cada sabotaje fue detectado por su prueba.

### 12.4 Helpers y scripts

`tests/common/mod.rs` aporta `Env` (directorio temporal + `Pos` + conexión `raw()` para inyección SQL), credenciales `admin/admin-1234` y `ana/cajero-1234`, `token()` (ids `op-N` thread-safe), `product()`, `sale_input()`, `sell()`, `approx()`, `assert_consistent()` y la macro `denied!`. `tests/common/v1_schema.sql` es el esquema antiguo usado como fixture.

```bash
./scripts/run-tests.sh
# 1/4 cargo test -p vyra-core
# 2/4 (si unshare está disponible) unshare -rn cargo test --offline -p vyra-core --test required_tests t8
# 3/4 pnpm test
# 4/4 pnpm exec tsc --noEmit

cd src-tauri && cargo test -p vyra-core
cargo test -p vyra-core --test money_cents
```

### 12.5 Pruebas del frontend

Vitest 3 con `jsdom` y Testing Library cubre la lógica que no pasa por el núcleo: **70 pruebas en 11 archivos** (`src/**/*.test.{ts,tsx}`).

| Archivo | Pruebas | Qué garantiza |
| --- | ---: | --- |
| `src/lib/money.test.ts` | 12 | Conversión texto ↔ centavos, redondeo del tercer decimal, signo, ida y vuelta, importe de partida y cantidades. |
| `src/lib/format.test.ts` | 4 | Fechas recortadas, fecha local y etiquetas de roles, pagos y movimientos. |
| `src/lib/errors.test.ts` | 3 | `errText` convierte texto, `Error` y valores arbitrarios sin lanzar. |
| `src/lib/id.test.ts` | 4 | `newToken` usa `randomUUID`, cae a `getRandomValues` y sigue generando un token sin `crypto`. |
| `src/lib/print.test.ts` | 5 | Sin impresora usa el diálogo; con impresora envía ESC/POS; si el ticket salió pero no se pudo anotar no reintenta; si RAW falla cae al diálogo; un fallo se avisa y se anota, pero nunca revierte la venta. |
| `src/lib/updater.test.ts` | 4 | El modo de actualización es `off` por defecto, se guarda el elegido, se ignoran valores desconocidos y fuera de Tauri no se consulta la red. |
| `src/pages/Auth/useResetAdmin.test.tsx` | 6 | Restablecimiento del administrador: validaciones, frase de confirmación y errores. |
| `src/pages/Sales/useSales.test.tsx` | 18 | Carrito, existencias, descuento, cambio, filtros, lector de código, token de idempotencia y cobro. |
| `src/pages/Products/catalog.test.ts` | 6 | Etiquetas, resumen y bloqueo de la importación con errores o sin productos; resumen del reporte aplicado. |
| `src/pages/Products/useCatalogIO.test.tsx` | 6 | Elegir archivo, cancelar el diálogo, error de archivo, importar con existencias y refrescar, exportar y plantilla. |
| `src/components/ErrorBoundary.test.tsx` | 2 | Pantalla de recuperación en lugar de ventana en blanco; reintento tras un error transitorio. |

Se ejecutan con `pnpm test` (`vitest run`) o `pnpm test:watch`. `pnpm build` incluye el typecheck de los archivos de prueba porque `tsconfig.json` abarca todo `src`.

---

## 13. Operación y mantenimiento

### 13.1 Tareas periódicas recomendadas

1. Abrir **Sistema → Respaldos → Crear respaldo** y guardar el `.db` fuera del equipo.
2. Ejecutar **Sistema → Verificación → Ejecutar comprobación** al menos una vez por semana o tras cualquier importación/migración.
3. Revisar **Sistema → Bitácora → Solo lo importante** para detectar arqueos con diferencia y bloqueos de login.
4. Mantener al menos un administrador activo.
5. Tras restaurar un respaldo, volver a iniciar sesión y comprobar la integridad.

### 13.2 Solución de problemas

| Síntoma | Causa probable | Acción |
| --- | --- | --- |
| «Abre la caja antes de registrar ventas» | No hay sesión `open` | Ir a Caja y abrir con el fondo inicial. |
| «No hay suficiente efectivo en caja» | Retiro mayor al esperado | Reducir el monto o registrar una entrada. |
| El cierre exige observación | `counted ≠ expected` | Escribir la explicación de faltante/sobrante. |
| «Demasiados intentos» | 5 fallos de login | Esperar 30 s (o reiniciar la app; el contador es en memoria). |
| «Ya existe un registro con ese valor» | SKU, código o usuario duplicado | Corregir el valor (la comparación de usuario ignora mayúsculas). |
| «La base de datos pertenece a una versión más nueva» | Se abrió una BD de una versión posterior | Usar la versión adecuada de la aplicación. |
| La verificación reporta `sale.payment` o `cash.expected` | BD manipulada externamente o fallo previo | Restaurar el respaldo automático más reciente. |
| No se puede desactivar al administrador | Es el último admin activo | Crear y activar otro administrador primero. |
| Tras restaurar, «Inicia sesión» | La restauración cierra la sesión por diseño | Volver a entrar. |
| «Olvidé la contraseña del administrador» | No hay restablecimiento dentro de la sesión | Cerrar sesión y usar «¿Olvidaste la contraseña?» en la pantalla de acceso: pide el usuario administrador, la contraseña nueva y la frase `RESTABLECER`. Queda en la bitácora. |

### 13.3 Limitaciones conocidas

- Importes enteros en centavos con tope de 999 999 999.99; hasta 1 000 000 de unidades por partida. Existencias y cantidades son decimales (venta por peso o volumen).
- La impresión directa ESC/POS funciona en Windows con una impresora térmica instalada y su nombre exacto escrito en **Ajustes → Impresora térmica**. Si el nombre está vacío o el envío RAW falla, se abre el diálogo del sistema sobre un área de 80 mm y el intento queda registrado. No hay selector de impresoras ni soporte para 58 mm.
- Restaurar un respaldo **reemplaza todos los datos** (se conserva `pos-prerestore-*.db`).
- Una venta cancelada solo se permite mientras su caja siga abierta; no hay devoluciones posteriores al cierre.
- Una instalación local admite **una sola sesión activa** (una ventana/terminal). No hay sesiones simultáneas ni multiusuario en red.

---

## 14. Limitaciones y deudas técnicas

Auditoría de preparación verificada contra el repositorio al 2 de diciembre de 2026. Lo que ya se corrigió (CI que llamaba a un `pnpm test` inexistente, `test-offline.sh` con un target inválido, archivos legacy en `src-tauri/src/`, `package-lock.json` duplicado, comandos `npm` en `tauri.conf.json`, `tests/_pendientes/` y la ausencia de pruebas de interfaz) no se repite aquí.

### 14.1 Deudas técnicas abiertas

1. **Artefactos sin el sufijo alpha.** El tag es `v0.1.0-alpha.N` y el release se marca como prerelease, pero `package.json`, `tauri.conf.json` y `Cargo.toml` declaran `0.1.0`, así que los instaladores salen como `VYRA_0.1.0_x64-setup.exe`. Windows MSI exige una versión numérica, por eso el prerelease no puede ir en el nombre del archivo; la distinción por fragmento vive en la etiqueta del release, no en el bundle. Consecuencia práctica: dos alpha descargados en la misma carpeta se sobrescriben.
2. **Actualizador opcional (integrado).** `tauri.conf.json` declara `plugins.updater` y `bundle.createUpdaterArtifacts`, y el workflow sube `latest.json` + los `.sig`. En tiempo de ejecución está **apagado por defecto** (`vyra.updates.mode = off`); el administrador elige en *Sistema → Actualizaciones* entre desactivado, avisar o automático. Como `/releases/latest` no incluye *prereleases*, la actualización solo llega cuando se publica un release estable. Ver §14.2.
3. **Impresión ESC/POS sin selector de impresoras.** La UI ya usa `render_ticket` y el spooler de Windows en modo RAW, pero el nombre de la impresora se escribe a mano y solo se soportan tickets de 80 mm. Falta enumerar impresoras y validar modelos concretos antes de venderlo como «plug and play».

### 14.2 Preparación para distribución y venta

Alcance evaluado: tiendas pequeñas e independientes (abarrotes, cremerías, carnicerías, misceláneas). El núcleo de venta, inventario, caja y respaldo está listo para un piloto asistido. Estas brechas separan la alpha de una venta abierta.

**P0 — bloquean la venta**

| Brecha | Efecto en el mostrador | Mitigación |
| --- | --- | --- |
| Instalador sin firma de código | Windows muestra «editor desconocido» en SmartScreen; un `.exe` de 2.35 MB sin firmar genera desconfianza | Certificado OV/EV o entrega asistida durante el piloto |
| Sin actualizador | Corregir un fallo exige reinstalar a mano en cada equipo | **Resuelto:** plugin `updater` + `createUpdaterArtifacts` + llaves; opcional por equipo (por defecto apagado) |
| Catálogo solo manual | Un abarrote con 300–800 SKU tarda horas en cargar su primer inventario | **Resuelto:** importación CSV/Excel con vista previa, validación por fila y exportación/plantilla |
| Impresión con diálogo del sistema | Cada ticket abría el diálogo y solo se ajustaba a 80 mm; con fila en el mostrador era lento | **Resuelto en Windows:** impresión RAW ESC/POS con el nombre configurado y respaldo al diálogo; quedan selector de dispositivos, 58 mm y validación de modelos concretos |

**Resuelto desde el 2 de diciembre de 2026:** la recuperación del administrador ya está en la pantalla de acceso (usuario, contraseña nueva y frase `RESTABLECER`), sin sesión iniciada, con bloqueo para cajeros y registro en la bitácora. La contrapartida es explícita: cualquiera con acceso físico al equipo puede usarla, igual que puede copiar o borrar `pos.db`.

**P1 — primer mes de piloto**

- Un solo precio por producto: falta precio de mayoreo/menudeo, habitual en abarrotes y cremerías.
- Clientes sin crédito ni abonos (fiado), habitual en abarrotes de barrio.
- El corte de caja se ve en pantalla, pero no se imprime ni se firma.
- Ventas y reportes no se exportan; el contador pedirá CSV.
- **Resuelto:** bloqueo de instancia única (`tauri-plugin-single-instance`); abrir la app dos veces enfoca la ventana existente. La interfaz incluye además un *Error Boundary* con opciones de reintentar o reiniciar, para no quedar en blanco ante un fallo de renderizado.
- Sin devoluciones posteriores al cierre de caja.
- Sin entrada de mercancía por proveedor: solo ajuste manual de existencias.
- El respaldo automático solo se dispara al cerrar caja; si nadie cierra, no hay copia.
- Sin diagnóstico exportable (bitácora, versión, estado de la BD) para soporte remoto.

**P2 — evolución**

- Tickets de 58 mm, etiquetas y báscula.
- Atajos de teclado, apartados, cotizaciones, multi-caja y multi-sucursal.
- Lotes y caducidad (farmacia, miscelánea).
- `LICENSE`, EULA y canal de soporte antes de distribuir fuera del piloto.

**Encaje por giro**

| Giro | Encaje | Falta para venderlo |
| --- | :---: | --- |
| Cremería | Alto | 58 mm y mayoreo |
| Carnicería | Alto | Báscula/etiquetas y merma |
| Abarrotes | Medio | Importación, mayoreo, fiado y devoluciones |
| Farmacia/miscelánea | Bajo | Lotes y caducidad |

**Veredicto:** alpha para piloto asistido con uno a tres negocios. No etiquetar `1.0` hasta cerrar los P0.

---

## 15. Glosario

| Término | Definición |
| --- | --- |
| **Arqueo** | Comparación entre el efectivo contado y el esperado al cerrar la caja. |
| **Candado de stock** | `UPDATE ... WHERE stock >= qty` dentro de la transacción; evita ventas que dejen existencias negativas. |
| **Centavos** | Unidad mínima monetaria; 100 centavos = 1 peso (o la moneda configurada). |
| **clientToken** | Identificador de idempotencia enviado por el frontend al cobrar. |
| **Folio** | Consecutivo legible de venta: `V-000001`. |
| **Idempotencia** | Repetir una operación con el mismo token produce el mismo resultado, sin duplicados. |
| **Kardex** | Historial de movimientos de inventario (`stock_movements`). |
| **Lockout** | Bloqueo temporal de login tras varios fallos. |
| **Pos** | Struct principal del núcleo; concentra BD, sesión y carpeta de respaldos. |
| **Replayed** | Indicador de que una venta ya existía y se devolvió en lugar de crear otra. |
| **Snapshot** | Copia de nombre, costo e impuesto del producto guardada en cada partida. |
| **Staged file** | Copia temporal donde se migra y valida un respaldo antes de volcarlo. |
| **VACUUM INTO** | API de SQLite que produce una copia consistente en un único archivo. |
| **`unshare -rn`** | Comando de Linux que crea un namespace de red sin interfaces (solo `lo`). |

---

## 16. Referencia rápida de archivos

| Archivo | Para qué sirve |
| --- | --- |
| `README.md` | Resumen ejecutivo, funciones vitales y compatibilidad. |
| `src-tauri/src/lib.rs` | **API real**: 50 comandos, inicialización de BD y `generate_handler!`. |
| `src-tauri/vyra-core/src/sales.rs` | Registro de venta, idempotencia e inyección de fallos. |
| `src-tauri/vyra-core/src/db.rs` | Esquema y migraciones v1/v2. |
| `src-tauri/vyra-core/src/money.rs` | Aritmética monetaria exacta. |
| `src-tauri/vyra-core/src/verify.rs` | Comprobación global de integridad. |
| `src-tauri/vyra-core/src/backup.rs` | Respaldos y restauración segura. |
| `src-tauri/vyra-core/src/inventory_io.rs` | Importación CSV/Excel con vista previa y exportación/plantilla del catálogo. |
| `src/pages/Products/useCatalogIO.ts` | Flujo de UI de importar/exportar inventario con diálogos nativos. |
| `src-tauri/tauri.conf.json` | Ventana, CSP y empaquetado. |
| `src-tauri/capabilities/default.json` | Permisos de la ventana principal. |
| `src/api.ts` | 50 wrappers de `invoke` usados por React. |
| `src/context.tsx` | Sesión, ajustes, moneda y notificaciones. |
| `src/App.tsx` | Navegación y layout principal. |
| `src/pages/<pagina>/` | Las 10 pantallas: `use<Pagina>.ts` (lógica) y `<Pagina>.tsx` (JSX). |
| `src/components/` | Componentes reutilizables (UI, Ticket) y `src/lib/` (dinero, fechas, impresión). |
| `src/styles/` | CSS por dominio, importado desde `src/styles/index.css`. |
| `scripts/run-tests.sh` | Suite completa (núcleo + sin red + frontend + typecheck). |
| `.github/workflows/release.yml` | Publicación de borradores prerelease (ver §14.1). |

---

*Documento generado a partir del análisis estático del código fuente. Para cambios en la API, actualizar simultáneamente `src-tauri/src/lib.rs`, `src/api.ts` y la sección 7 de este documento.*
