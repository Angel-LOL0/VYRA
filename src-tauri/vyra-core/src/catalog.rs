use crate::audit::audit;
use crate::{money, nz, Category, Pos, Product, ProductInput, Result, Role};
use rusqlite::{params, OptionalExtension, Row};

const PRODUCT_SELECT: &str = "SELECT p.id, p.sku, p.barcode, p.name, p.category_id, c.name, \
     p.price, p.cost, p.stock, p.min_stock, p.tax_rate, p.track_stock, p.active \
     FROM products p LEFT JOIN categories c ON c.id = p.category_id";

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
    pub fn save_product(&self, input: ProductInput) -> Result<i64> {
        let admin = self.admin()?;
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err("El nombre del producto es obligatorio".into());
        }
        money::check(input.price, "El precio")?;
        money::check(input.cost, "El costo")?;
        if !input.stock.is_finite() || !input.min_stock.is_finite() || input.stock < 0.0 || input.min_stock < 0.0 {
            return Err("Las existencias no pueden ser negativas".into());
        }
        if !(0.0..=100.0).contains(&input.tax_rate) {
            return Err("El impuesto debe estar entre 0 y 100".into());
        }
        let sku = nz(input.sku);
        let barcode = nz(input.barcode);

        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let id = match input.id {
            Some(id) => {
                let changed = tx.execute(
                    "UPDATE products SET sku=?1, barcode=?2, name=?3, category_id=?4, price=?5, cost=?6, \
                     min_stock=?7, tax_rate=?8, track_stock=?9, active=?10 WHERE id=?11",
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
                     tax_rate, track_stock, active) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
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
                        input.active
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
