use crate::audit::audit;
use crate::{nz, Customer, CustomerInput, Pos, Result};
use rusqlite::params;

impl Pos {
    pub fn list_customers(&self, search: Option<String>) -> Result<Vec<Customer>> {
        self.user()?;
        let conn = self.conn()?;
        let mut sql = String::from(
            "SELECT c.id, c.name, c.phone, c.email, c.address, \
             COALESCE((SELECT SUM(s.total) FROM sales s WHERE s.customer_id = c.id AND s.status = 'completed'), 0) \
             FROM customers c WHERE 1=1",
        );
        let mut args: Vec<String> = Vec::new();
        if let Some(s) = search.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            sql.push_str(" AND (c.name LIKE ?1 OR c.phone LIKE ?1 OR c.email LIKE ?1)");
            args.push(format!("%{s}%"));
        }
        sql.push_str(" ORDER BY c.name COLLATE NOCASE");
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(args.iter()), |r| {
                Ok(Customer {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    phone: r.get(2)?,
                    email: r.get(3)?,
                    address: r.get(4)?,
                    total_spent: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Cajeros y administradores pueden dar de alta / editar clientes.
    pub fn save_customer(&self, input: CustomerInput) -> Result<i64> {
        let user = self.user()?;
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err("El nombre del cliente es obligatorio".into());
        }
        let (phone, email, address) = (nz(input.phone), nz(input.email), nz(input.address));
        let conn = self.conn()?;
        let id = match input.id {
            Some(id) => {
                let changed = conn.execute(
                    "UPDATE customers SET name=?1, phone=?2, email=?3, address=?4 WHERE id=?5",
                    params![name, phone, email, address, id],
                )?;
                if changed == 0 {
                    return Err("Cliente no encontrado".into());
                }
                id
            }
            None => {
                conn.execute(
                    "INSERT INTO customers (name, phone, email, address) VALUES (?1,?2,?3,?4)",
                    params![name, phone, email, address],
                )?;
                conn.last_insert_rowid()
            }
        };
        audit(&conn, Some(&user), "customer.save", &format!("{name} (#{id})"))?;
        Ok(id)
    }

    pub fn delete_customer(&self, id: i64) -> Result<()> {
        let admin = self.admin()?;
        let conn = self.conn()?;
        conn.execute("DELETE FROM customers WHERE id = ?1", params![id])?;
        audit(&conn, Some(&admin), "customer.delete", &format!("#{id}"))?;
        Ok(())
    }
}
