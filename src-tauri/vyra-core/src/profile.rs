use crate::audit::audit;
use crate::db::SETTING_KEYS;
use crate::settings::validate_setting;
use crate::{money, nz, round_qty, ImportReport, Pos, Profile, ProfileCustomer, ProfileProduct, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

/// v1: precios y costos como decimales (25.99). v2: en centavos enteros (2599). v3: unidad/mayoreo. v4: unidades l/ml.
pub const PROFILE_VERSION: u32 = 4;

fn normalize_sale_unit(v: &str) -> &'static str {
    match v.trim().to_lowercase().as_str() {
        "kg" | "kilo" | "kilos" => "kg",
        "g" | "gr" | "gramo" | "gramos" => "g",
        "l" | "lt" | "lts" | "litro" | "litros" => "l",
        "ml" | "mililitro" | "mililitros" => "ml",
        _ => "pz",
    }
}

/// Perfiles exportados por versiones anteriores traen importes decimales: se convierten a
/// centavos leyendo el TEXTO del número (sin pasar por operaciones de punto flotante).
fn upgrade_v1_to_v2(v: &mut serde_json::Value) {
    if let Some(products) = v.get_mut("products").and_then(|p| p.as_array_mut()) {
        for p in products {
            for key in ["price", "cost"] {
                let cents = p.get(key).and_then(|x| x.as_number()).and_then(|n| money::parse(&n.to_string()));
                if let Some(c) = cents {
                    p[key] = serde_json::json!(c);
                }
            }
        }
    }
    v["version"] = serde_json::json!(2);
}

fn upgrade_v2_to_v3(v: &mut serde_json::Value) {
    if let Some(products) = v.get_mut("products").and_then(|p| p.as_array_mut()) {
        for p in products {
            let u = p.get("sale_unit").and_then(|x| x.as_str()).unwrap_or("pz");
            p["sale_unit"] = serde_json::json!(normalize_sale_unit(u));
            if p.get("wholesale_price").is_none() { p["wholesale_price"] = serde_json::json!(0); }
        }
    }
    v["version"] = serde_json::json!(3);
}

fn upgrade_v3_to_v4(v: &mut serde_json::Value) {
    // v4: permite unidades l/ml; normalizamos por si vienen alias.
    if let Some(products) = v.get_mut("products").and_then(|p| p.as_array_mut()) {
        for p in products {
            let u = p.get("sale_unit").and_then(|x| x.as_str()).unwrap_or("pz");
            p["sale_unit"] = serde_json::json!(normalize_sale_unit(u));
        }
    }
    v["version"] = serde_json::json!(4);
}

fn category_id(tx: &Connection, name: &str, report: &mut ImportReport) -> Result<i64> {
    let name = name.trim();
    let added = tx.execute("INSERT OR IGNORE INTO categories (name) VALUES (?1)", params![name])?;
    if added > 0 {
        report.categories_added += 1;
    }
    Ok(tx.query_row("SELECT id FROM categories WHERE name = ?1", params![name], |r| r.get(0))?)
}

fn find_product(tx: &Connection, p: &ProfileProduct, sku: &Option<String>, barcode: &Option<String>) -> Result<Option<i64>> {
    if let Some(s) = sku {
        if let Some(id) = tx
            .query_row("SELECT id FROM products WHERE sku = ?1", params![s], |r| r.get(0))
            .optional()?
        {
            return Ok(Some(id));
        }
    }
    if let Some(b) = barcode {
        if let Some(id) = tx
            .query_row("SELECT id FROM products WHERE barcode = ?1", params![b], |r| r.get(0))
            .optional()?
        {
            return Ok(Some(id));
        }
    }
    // Sin SKU ni código: se identifica por nombre.
    if sku.is_none() && barcode.is_none() {
        return Ok(tx
            .query_row(
                "SELECT id FROM products WHERE name = ?1 COLLATE NOCASE ORDER BY id LIMIT 1",
                params![p.name.trim()],
                |r| r.get(0),
            )
            .optional()?);
    }
    Ok(None)
}

impl Pos {
    /// Exporta un perfil portable: configuración, categorías, productos y clientes.
    /// No incluye usuarios, contraseñas ni ventas.
    pub fn export_profile(&self) -> Result<Profile> {
        self.admin()?;
        let conn = self.conn()?;
        let mut settings = std::collections::HashMap::new();
        for k in SETTING_KEYS {
            if let Some(v) = crate::settings::get_setting(&conn, k)? {
                settings.insert(k.to_string(), v);
            }
        }
        let categories = {
            let mut stmt = conn.prepare("SELECT name FROM categories ORDER BY name COLLATE NOCASE")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };
                let products = {
            let mut stmt = conn.prepare(
                "SELECT p.sku, p.barcode, p.name, c.name, p.price, p.cost, p.stock, p.min_stock, p.tax_rate, p.track_stock, p.sale_unit, p.wholesale_price \
                 FROM products p LEFT JOIN categories c ON c.id = p.category_id WHERE p.active = 1 \
                 ORDER BY p.name COLLATE NOCASE",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(ProfileProduct {
                        sku: r.get(0)?,
                        barcode: r.get(1)?,
                        name: r.get(2)?,
                        category: r.get(3)?,
                        price: r.get(4)?,
                        cost: r.get(5)?,
                        stock: r.get(6)?,
                        min_stock: r.get(7)?,
                        tax_rate: r.get(8)?,
                        track_stock: r.get(9)?,
                        sale_unit: r.get::<_, Option<String>>(10)?.unwrap_or_else(|| "pz".into()),
                        wholesale_price: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };
        let customers = {
            let mut stmt =
                conn.prepare("SELECT name, phone, email, address FROM customers ORDER BY name COLLATE NOCASE")?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(ProfileCustomer { name: r.get(0)?, phone: r.get(1)?, email: r.get(2)?, address: r.get(3)? })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };
        Ok(Profile { version: PROFILE_VERSION, settings, categories, products, customers })
    }

    pub fn export_profile_to(&self, path: &Path) -> Result<()> {
        let profile = self.export_profile()?;
        std::fs::write(path, serde_json::to_string_pretty(&profile)?)?;
        let admin = self.admin()?;
        let conn = self.conn()?;
        audit(&conn, Some(&admin), "profile.export", &path.display().to_string())?;
        Ok(())
    }

    pub fn import_profile_from(&self, path: &Path) -> Result<ImportReport> {
        let text = std::fs::read_to_string(path)?;
        self.import_profile(&text)
    }

    /// Importa un perfil FUSIONÁNDOLO con lo existente (solo administradores):
    ///
    /// * Nunca borra productos, clientes ni categorías.
    /// * Un producto que ya existe (por SKU, código o, si no los tiene, por nombre) solo actualiza
    ///   nombre, categoría, precio, costo, mínimo e impuesto. Sus existencias NO se tocan.
    /// * Un producto nuevo se crea con la existencia indicada y su movimiento de inventario inicial.
    /// * Todo ocurre en una transacción: si algo falla, no se importa nada.
    pub fn import_profile(&self, json: &str) -> Result<ImportReport> {
        let admin = self.admin()?;
        let mut raw: serde_json::Value = serde_json::from_str(json)?;
        match raw.get("version").and_then(|v| v.as_u64()) {
            Some(1) => { upgrade_v1_to_v2(&mut raw); upgrade_v2_to_v3(&mut raw); upgrade_v3_to_v4(&mut raw); }
            Some(2) => { upgrade_v2_to_v3(&mut raw); upgrade_v3_to_v4(&mut raw); }
            Some(3) => { upgrade_v3_to_v4(&mut raw); }
            Some(4) => {}
            other => return Err(format!("Versi?n de perfil no compatible: {}", other.map_or("?".into(), |v| v.to_string())).into()),
        }
        let profile: Profile = serde_json::from_value(raw)?;
        for (k, v) in &profile.settings {
            // Se ignoran claves desconocidas de versiones futuras; las conocidas se validan.
            if SETTING_KEYS.contains(&k.as_str()) {
                validate_setting(k, v)?;
            }
        }
        for p in &profile.products {
            if p.name.trim().is_empty() {
                return Err("Hay un producto sin nombre en el perfil".into());
            }
            let bad_money = money::check(p.price, "El precio").is_err() || money::check(p.cost, "El costo").is_err();
            if bad_money
                || !p.stock.is_finite()
                || !p.min_stock.is_finite()
                || p.stock < 0.0
                || p.min_stock < 0.0
                || !(0.0..=100.0).contains(&p.tax_rate)
            {
                return Err(format!("Datos no válidos en el producto «{}»", p.name).into());
            }
        }

        let mut report = ImportReport::default();
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;

        for (k, v) in &profile.settings {
            if SETTING_KEYS.contains(&k.as_str()) {
                tx.execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, v.trim()],
                )?;
                report.settings_updated += 1;
            }
        }

        for name in &profile.categories {
            if !name.trim().is_empty() {
                category_id(&tx, name, &mut report)?;
            }
        }

        for p in &profile.products {
            let sku = nz(p.sku.clone());
            let barcode = nz(p.barcode.clone());
            let cat = match nz(p.category.clone()) {
                Some(c) => Some(category_id(&tx, &c, &mut report)?),
                None => None,
            };
            match find_product(&tx, p, &sku, &barcode)? {
                Some(id) => {
                    let unit = normalize_sale_unit(&p.sale_unit);
                    tx.execute(
                        "UPDATE products SET name=?1, category_id=?2, price=?3, cost=?4, min_stock=?5, tax_rate=?6,                          sku = COALESCE(sku, ?7), barcode = COALESCE(barcode, ?8), sale_unit=?9, wholesale_price=?10 WHERE id=?11",
                        params![p.name.trim(), cat, p.price, p.cost, p.min_stock, p.tax_rate, sku, barcode, unit, p.wholesale_price, id],
                    )?;
                    report.products_updated += 1;
                }
                None => {
                    let stock = if p.track_stock { round_qty(p.stock) } else { 0.0 };
                    let unit = normalize_sale_unit(&p.sale_unit);
                    tx.execute(
                        "INSERT INTO products (sku, barcode, name, category_id, price, cost, stock, min_stock, tax_rate, track_stock, active, sale_unit, wholesale_price) \
                         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,1,?11,?12)",
                        params![sku, barcode, p.name.trim(), cat, p.price, p.cost, stock, p.min_stock, p.tax_rate, p.track_stock, unit, p.wholesale_price],
                    )?;
                    let id = tx.last_insert_rowid();
                    if stock > 0.0 {
                        tx.execute(
                            "INSERT INTO stock_movements (product_id, user_id, kind, quantity, note) \
                             VALUES (?1, ?2, 'initial', ?3, 'Importado desde perfil')",
                            params![id, admin.id, stock],
                        )?;
                    }
                    report.products_added += 1;
                }
            }
        }

        for c in &profile.customers {
            let name = c.name.trim();
            if name.is_empty() {
                continue;
            }
            let (phone, email, address) = (nz(c.phone.clone()), nz(c.email.clone()), nz(c.address.clone()));
            let exists: i64 = tx.query_row(
                "SELECT COUNT(*) FROM customers WHERE name = ?1 COLLATE NOCASE \
                 AND COALESCE(phone,'') = COALESCE(?2,'') AND COALESCE(email,'') = COALESCE(?3,'')",
                params![name, phone, email],
                |r| r.get(0),
            )?;
            if exists == 0 {
                tx.execute(
                    "INSERT INTO customers (name, phone, email, address) VALUES (?1,?2,?3,?4)",
                    params![name, phone, email, address],
                )?;
                report.customers_added += 1;
            }
        }

        audit(
            &tx,
            Some(&admin),
            "profile.import",
            &format!(
                "+{} productos, {} actualizados, +{} categorías, +{} clientes",
                report.products_added, report.products_updated, report.categories_added, report.customers_added
            ),
        )?;
        tx.commit()?;
        Ok(report)
    }
}
