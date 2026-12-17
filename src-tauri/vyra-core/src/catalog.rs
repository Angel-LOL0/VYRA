use crate::audit::audit;
use crate::{money, nz, Category, Pos, Product, ProductInput, Result, Role};
use rusqlite::{params, Connection, OptionalExtension, Row};

const PRODUCT_SELECT: &str = "SELECT p.id, p.sku, p.barcode, p.name, p.category_id, c.name, \
     p.price, p.cost, p.stock, p.min_stock, p.tax_rate, p.track_stock, p.active, p.sale_unit, p.wholesale_price \
     FROM products p LEFT JOIN categories c ON c.id = p.category_id";

fn fold(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        '\u{00e1}' | '\u{00e0}' | '\u{00e4}' | '\u{00e2}' => 'a',
        '\u{00e9}' | '\u{00e8}' | '\u{00eb}' | '\u{00ea}' => 'e',
        '\u{00ed}' | '\u{00ec}' | '\u{00ef}' | '\u{00ee}' => 'i',
        '\u{00f3}' | '\u{00f2}' | '\u{00f6}' | '\u{00f4}' => 'o',
        '\u{00fa}' | '\u{00f9}' | '\u{00fc}' | '\u{00fb}' => 'u',
        '\u{00f1}' => 'n',
        other => other,
    }
}

/// Genera un SKU sugerido a partir del nombre (ej: "Coca-Cola Vidrio 3L" -> "CO-CA-VI-3L").
/// Regla: separa por espacios/guiones; por palabra toma las primeras 2 letras (may?sculas,
/// sin acentos) y conserva d?gitos; si el token es n?mero+unidad (3L, 500ML) lo conserva.
/// Une con '-'. Si queda vac?o usa "PROD".
fn suggest_sku(name: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    // separar por cualquier caracter no alfanum?rico
    let mut token = String::new();
    let mut tokens: Vec<String> = Vec::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            token.push(c);
        } else if !token.is_empty() {
            tokens.push(std::mem::take(&mut token));
        }
    }
    if !token.is_empty() { tokens.push(token); }

    for clean in tokens {
        let has_letter = clean.chars().any(|c| c.is_alphabetic());
        let has_digit = clean.chars().any(|c| c.is_ascii_digit());
        if !has_letter && has_digit {
            // solo n?meros
            parts.push(clean.to_uppercase());
            continue;
        }
        if has_letter && has_digit {
            // mezcla tipo 3L / 500ml: conservar d?gitos + letras de unidad
            let mut digits = String::new();
            let mut letters = String::new();
            for c in clean.chars() {
                if c.is_ascii_digit() { digits.push(c); }
                else if c.is_alphabetic() { letters.push(fold(c)); }
            }
            let mut t = digits;
            t.push_str(&letters.to_uppercase());
            if !t.is_empty() { parts.push(t); }
            continue;
        }
        // solo letras
        let mut letters = String::new();
        for c in clean.chars() {
            if c.is_alphabetic() {
                if letters.chars().count() < 2 { letters.push(fold(c)); }
                else { break; }
            }
        }
        if !letters.is_empty() { parts.push(letters.to_uppercase()); }
    }
    let mut sku = parts.join("-");
    if sku.is_empty() { sku = "PROD".into(); }
    if sku.chars().count() > 24 { sku = sku.chars().take(24).collect(); }
    sku
}

fn sku_exists(conn: &Connection, sku: &str, exclude_id: Option<i64>) -> Result<bool> {
    let n: i64 = match exclude_id {
        Some(id) => conn.query_row(
            "SELECT COUNT(*) FROM products WHERE LOWER(sku) = LOWER(?1) AND id <> ?2",
            params![sku, id],
            |r| r.get(0),
        )?,
        None => conn.query_row(
            "SELECT COUNT(*) FROM products WHERE LOWER(sku) = LOWER(?1)",
            params![sku],
            |r| r.get(0),
        )?,
    };
    Ok(n > 0)
}

fn unique_sku(conn: &Connection, name: &str, exclude_id: Option<i64>) -> Result<String> {
    let base = suggest_sku(name);
    let candidate = base.clone();
    if !sku_exists(conn, &candidate, exclude_id)? { return Ok(candidate); }
    for i in 2..=999 {
        let suffix = format!("-{i}");
        let max_base = 24usize.saturating_sub(suffix.chars().count());
        let trimmed: String = base.chars().take(max_base).collect();
        let candidate = format!("{trimmed}{suffix}");
        if !sku_exists(conn, &candidate, exclude_id)? { return Ok(candidate); }
    }
    // fallback extremadamente raro
    Ok(format!("PRD-{}", chrono_like_id()))
}

fn chrono_like_id() -> String {
    // id simple basado en timestamp de sistema para evitar colisiones improbables
    use std::time::{SystemTime, UNIX_EPOCH};
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    format!("{}", ms % 100000000)
}

fn map_product(r: &Row) -> rusqlite::Result<Product> {
    Ok(Product {
        id: r.get(0)?,
        sku: r.get(1)?,
        barcode: r.get(2)?,
        name: r.get(3)?,
        category_id: r.get(4)?,
        category_name: r.get(5)?,
        price: r.get(6)?,
        cost: r.get(7)?,
        stock: r.get(8)?,
        min_stock: r.get(9)?,
        tax_rate: r.get(10)?,
        track_stock: r.get(11)?,
        active: r.get(12)?,
        sale_unit: r.get::<_, Option<String>>(13)?.unwrap_or_else(|| "pz".into()),
        wholesale_price: r.get::<_, Option<i64>>(14)?.unwrap_or(0),
    })
}

impl Pos {
    // ---------- Categorías ----------

    pub fn list_categories(&self) -> Result<Vec<Category>> {
        self.user()?;
        let conn = self.conn()?;
        let mut stmt = conn.prepare("SELECT id, name FROM categories ORDER BY name COLLATE NOCASE")?;
        let rows = stmt
            .query_map([], |r| Ok(Category { id: r.get(0)?, name: r.get(1)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn save_category(&self, name: &str) -> Result<i64> {
        let admin = self.admin()?;
        let name = name.trim();
        if name.is_empty() {
            return Err("El nombre de la categoría es obligatorio".into());
        }
        let conn = self.conn()?;
        conn.execute("INSERT INTO categories (name) VALUES (?1)", params![name])?;
        let id = conn.last_insert_rowid();
        audit(&conn, Some(&admin), "category.create", name)?;
        Ok(id)
    }

    pub fn delete_category(&self, id: i64) -> Result<()> {
        let admin = self.admin()?;
        let conn = self.conn()?;
        conn.execute("DELETE FROM categories WHERE id = ?1", params![id])?;
        audit(&conn, Some(&admin), "category.delete", &id.to_string())?;
        Ok(())
    }

    // ---------- Productos ----------

    pub fn list_products(&self, search: Option<String>, include_inactive: bool) -> Result<Vec<Product>> {
        let user = self.user()?;
        let conn = self.conn()?;
        let mut sql = format!("{PRODUCT_SELECT} WHERE 1=1");
        // Los cajeros solo ven productos activos.
        if !(include_inactive && user.role == Role::Admin) {
            sql.push_str(" AND p.active = 1");
        }
        let mut args: Vec<String> = Vec::new();
        if let Some(s) = search.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            sql.push_str(" AND (p.name LIKE ?1 OR p.sku LIKE ?1 OR p.barcode LIKE ?1)");
            args.push(format!("%{s}%"));
        }
        sql.push_str(" ORDER BY p.name COLLATE NOCASE");
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(args.iter()), map_product)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Busca un producto activo por código de barras o SKU exacto (lector de códigos).
    pub fn get_product_by_code(&self, code: &str) -> Result<Option<Product>> {
        self.user()?;
        let conn = self.conn()?;
        let sql = format!("{PRODUCT_SELECT} WHERE p.active = 1 AND (p.barcode = ?1 OR p.sku = ?1) LIMIT 1");
        Ok(conn.query_row(&sql, params![code.trim()], map_product).optional()?)
    }

    /// Crea o edita un producto (solo administradores). Al editar NO se cambian las existencias:
    /// para eso existe `adjust_stock`, que deja rastro en el kardex.
        pub fn save_product(&self, mut input: ProductInput) -> Result<i64> {
        let admin = self.admin()?;
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err("El nombre del producto es obligatorio".into());
        }
        input.sale_unit = input.sale_unit.trim().to_lowercase();
        if input.sale_unit.is_empty() { input.sale_unit = "pz".into(); }
        if !matches!(input.sale_unit.as_str(), "pz" | "kg" | "g" | "l" | "ml") {
            return Err("Unidad no v?lida. Usa pieza (pz), kilo (kg), gramo (g), litro (l) o mililitro (ml)".into());
        }
        money::check(input.price, "El precio")?;
        money::check(input.cost, "El costo")?;
        money::check(input.wholesale_price, "El precio de mayoreo")?;
        if !input.stock.is_finite() || !input.min_stock.is_finite() || input.stock < 0.0 || input.min_stock < 0.0 {
            return Err("Las existencias no pueden ser negativas".into());
        }
        if !(0.0..=100.0).contains(&input.tax_rate) {
            return Err("El impuesto debe estar entre 0 y 100".into());
        }
        let mut sku = nz(input.sku);
        let barcode = nz(input.barcode);
        let sale_unit = input.sale_unit;

        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        if sku.is_none() {
            sku = Some(unique_sku(&tx, &name, input.id)?);
        }
        let id = match input.id {
            Some(id) => {
                let changed = tx.execute(
                    "UPDATE products SET sku=?1, barcode=?2, name=?3, category_id=?4, price=?5, cost=?6, \
                     min_stock=?7, tax_rate=?8, track_stock=?9, active=?10, sale_unit=?11, wholesale_price=?12 WHERE id=?13",
                    params![
                        sku,
                        barcode,
                        name,
                        input.category_id,
                        input.price,
                        input.cost,
                        input.min_stock,
                        input.tax_rate,
                        input.track_stock,
                        input.active,
                        sale_unit,
                        input.wholesale_price,
                        id
                    ],
                )?;
                if changed == 0 {
                    return Err("Producto no encontrado".into());
                }
                audit(&tx, Some(&admin), "product.update", &format!("{name} (#{id})"))?;
                id
            }
            None => {
                let stock = if input.track_stock { input.stock } else { 0.0 };
                tx.execute(
                    "INSERT INTO products (sku, barcode, name, category_id, price, cost, stock, min_stock, \
                     tax_rate, track_stock, active, sale_unit, wholesale_price) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                    params![
                        sku,
                        barcode,
                        name,
                        input.category_id,
                        input.price,
                        input.cost,
                        stock,
                        input.min_stock,
                        input.tax_rate,
                        input.track_stock,
                        input.active,
                        sale_unit,
                        input.wholesale_price
                    ],
                )?;
                let id = tx.last_insert_rowid();
                if stock > 0.0 {
                    tx.execute(
                        "INSERT INTO stock_movements (product_id, user_id, kind, quantity, note) \
                         VALUES (?1, ?2, 'initial', ?3, 'Inventario inicial')",
                        params![id, admin.id, stock],
                    )?;
                }
                audit(&tx, Some(&admin), "product.create", &format!("{name} (#{id})"))?;
                id
            }
        };
        tx.commit()?;
        Ok(id)
    }

    /// Baja lógica: el producto queda inactivo pero conserva su historial.
    pub fn delete_product(&self, id: i64) -> Result<()> {
        let admin = self.admin()?;
        let conn = self.conn()?;
        conn.execute("UPDATE products SET active = 0 WHERE id = ?1", params![id])?;
        audit(&conn, Some(&admin), "product.deactivate", &format!("#{id}"))?;
        Ok(())
    }
}
