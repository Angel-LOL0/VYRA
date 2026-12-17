//! Importación y exportación del catálogo en CSV y Excel (sin conexión a Internet).
//!
//! * La importación **primero se previsualiza**: [`Pos::preview_catalog_import`] lee el
//!   archivo y devuelve qué se crearía/actualizaría y qué filas tienen errores, sin
//!   escribir nada. [`Pos::import_catalog_from`] vuelve a validar y solo aplica si no
//!   hay ni un error (todo o nada, en una sola transacción).
//! * La fusión sigue las mismas reglas que el perfil del negocio: un producto se
//!   identifica por SKU, luego por código de barras y, si no trae ninguno, por nombre.
//!   Las existencias de un producto existente **no se pisan** salvo que se pida
//!   expresamente con `update_stock` (y aun así queda registro en el kardex).
//! * La exportación usa CSV UTF-8 con BOM y punto y coma (lo que Excel espera en
//!   español) o un `.xlsx` real con números y encabezados en negrita.

use crate::audit::audit;
use crate::money::{self, MAX_QTY};
use crate::{round_qty, CatalogImportPreview, CatalogImportReport, CatalogPreviewRow, ImportRowError, Pos, Result};
use calamine::{open_workbook_auto, Data, Reader};
use rusqlite::{params, Connection};
use rust_xlsxwriter::{Format, Workbook, XlsxError};
use std::collections::HashMap;
use std::path::Path;

/// Encabezados que se generan al exportar y que la importación reconoce.
const HEADERS: [&str; 12] = [
    "Nombre",
    "SKU",
    "Código de barras",
    "Categoría",
    "Precio",
    "Costo",
    "Existencia",
    "Stock mínimo",
    "Impuesto (%)",
    "Controlar inventario",
    "Unidad (pz/kg/g/l/ml)",
    "Precio mayoreo",
];

const INSTRUCTIONS: [&str; 9] = [
    "Plantilla de inventario de VYRA",
    "",
    "1. Llena una fila por producto en la hoja «Inventario». No cambies los encabezados.",
    "2. «Nombre» y «Precio» son obligatorios para productos nuevos.",
    "3. Para actualizar un producto que ya existe, conserva su SKU, su código de barras o su nombre.",
    "4. «Existencia» solo se aplica a productos nuevos. Para pisar existencias de productos ya existentes, marca la opción al importar.",
    "5. «Impuesto (%)» es un porcentaje: 16, 8.5, 0…",
    "6. «Controlar inventario» acepta Sí o No (No para servicios).",
    "7. Los acentos y la coma decimal (25,99) se leen sin problema.",
];

// ---------- Modelo interno ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    Name,
    Sku,
    Barcode,
    Category,
    Price,
    Cost,
    Stock,
    MinStock,
    TaxRate,
    TrackStock,
    SaleUnit,
    WholesalePrice,
}

struct Table {
    format: &'static str,
    headers: Vec<String>,
    /// (número de fila tal como se ve en Excel, celdas)
    rows: Vec<(u32, Vec<String>)>,
}

struct ProductRef {
    id: i64,
    sku: Option<String>,
    barcode: Option<String>,
    name: String,
    category_id: Option<i64>,
    price: i64,
    cost: i64,
    stock: f64,
    min_stock: f64,
    tax_rate: f64,
    track_stock: bool,
    sale_unit: String,
    wholesale_price: i64,
}

struct Lookup {
    products: Vec<ProductRef>,
    by_sku: HashMap<String, usize>,
    by_barcode: HashMap<String, usize>,
    by_name: HashMap<String, usize>,
    categories: HashMap<String, i64>,
    default_tax: f64,
}

struct PreparedRow {
    existing_id: Option<i64>,
    name: String,
    sku: Option<String>,
    barcode: Option<String>,
    category: Option<String>,
    /// Categoría actual cuando el archivo no trae columna de categoría.
    category_keep: Option<i64>,
    price: i64,
    cost: i64,
    stock: f64,
    stock_provided: bool,
    min_stock: f64,
    tax_rate: f64,
    track_stock: bool,    sale_unit: String,
    wholesale_price: i64,
}

struct Prepared {
    preview: CatalogImportPreview,
    rows: Vec<PreparedRow>,
    categories: HashMap<String, i64>,
}

struct ExportProduct {
    name: String,
    sku: String,
    barcode: String,
    category: String,
    price: i64,
    cost: i64,
    stock: f64,
    min_stock: f64,
    tax_rate: f64,
    track_stock: bool,
    sale_unit: String,
    wholesale_price: i64,
}

// ---------- Lectura de archivos ----------

fn fold_char(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        _ => c,
    }
}

/// Minúsculas, sin acentos y con un solo espacio entre palabras.
fn normalize(s: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in s.chars() {
        let c = fold_char(c);
        if c.is_ascii_alphanumeric() {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c.to_ascii_lowercase());
        } else {
            space = true;
        }
    }
    out
}

fn field_for_header(header: &str) -> Option<Field> {
    match normalize(header).as_str() {
        "nombre" | "nombre del producto" | "producto" | "name" | "descripcion" | "descripcion del producto"
        | "concepto" | "articulo" => Some(Field::Name),
        "sku" | "clave" | "codigo" | "codigo interno" | "clave interna" | "code" => Some(Field::Sku),
        "codigo de barras" | "codigo de barra" | "barcode" | "ean" | "upc" | "codigo ean" => Some(Field::Barcode),
        "categoria" | "category" | "departamento" | "familia" | "linea" => Some(Field::Category),
        "precio" | "precio de venta" | "precio venta" | "price" | "pvp" | "precio publico" | "precio unitario" => {
            Some(Field::Price)
        }
        "costo" | "coste" | "cost" | "precio de compra" | "precio costo" => Some(Field::Cost),
        "existencia" | "existencias" | "stock" | "cantidad" | "inventario" | "stock actual" | "unidades" => {
            Some(Field::Stock)
        }
        "stock minimo" | "minimo" | "minimo de existencias" | "minimo de inventario" | "min stock" | "minimo de stock"
        | "punto de reorden" => Some(Field::MinStock),
        "impuesto" | "iva" | "tax" | "tasa" | "tasa de impuesto" | "impuesto pct" | "iva pct" => Some(Field::TaxRate),
        "controlar inventario" | "control de inventario" | "inventariable" | "track stock" | "maneja inventario"
        | "se controla inventario" => Some(Field::TrackStock),
        "unidad" | "unidadpzkg g" | "unidad(pz/kg/g)" | "unidaddeventa" | "saleunit" | "unit" | "ud" | "uds" => Some(Field::SaleUnit),
        "preciomayoreo" | "mayoreo" | "wholesale" | "wholesaleprice" | "preciomayor" | "precioalpor mayor" => Some(Field::WholesalePrice),
        _ => None,
    }
}

fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let (text, _, _) = encoding_rs::UTF_8.decode(&bytes[3..]);
        return text.into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (text, _, _) = encoding_rs::UTF_16LE.decode(&bytes[2..]);
        return text.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (text, _, _) = encoding_rs::UTF_16BE.decode(&bytes[2..]);
        return text.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => {
            // CSV guardado por Excel en español (Windows-1252/Latin-1).
            let (text, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
            text.into_owned()
        }
    }
}

fn detect_delimiter(text: &str) -> u8 {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut counts = [(b';', 0usize), (b',', 0), (b'\t', 0), (b'|', 0)];
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
            continue;
        }
        if !in_quotes {
            for (delimiter, count) in counts.iter_mut() {
                if c as u32 == *delimiter as u32 {
                    *count += 1;
                }
            }
        }
    }
    let (semicolon, comma, tab, pipe) = (counts[0].1, counts[1].1, counts[2].1, counts[3].1);
    if semicolon > 0 && semicolon >= comma && semicolon >= tab && semicolon >= pipe {
        b';'
    } else if tab > 0 && tab >= comma && tab >= pipe {
        b'\t'
    } else if pipe > 0 && pipe >= comma {
        b'|'
    } else {
        b','
    }
}

fn read_csv(path: &Path) -> Result<Table> {
    let bytes = std::fs::read(path)?;
    let text = decode_text(&bytes);
    let delimiter = detect_delimiter(&text);
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let mut records: Vec<Vec<String>> = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| format!("No se pudo leer el CSV: {e}"))?;
        let row: Vec<String> = record.iter().map(|value| value.trim().to_string()).collect();
        if row.iter().any(|value| !value.is_empty()) {
            records.push(row);
        }
    }
    if records.is_empty() {
        return Err("El archivo está vacío.".into());
    }
    let headers = records.remove(0);
    let rows = records
        .into_iter()
        .enumerate()
        .map(|(index, row)| ((index + 2) as u32, row))
        .collect();
    Ok(Table { format: "csv", headers, rows })
}

fn number_text(value: f64) -> String {
    if !value.is_finite() {
        String::new()
    } else if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(value) => value.trim().to_string(),
        Data::Float(value) => number_text(*value),
        Data::Int(value) => value.to_string(),
        Data::Bool(value) => {
            if *value {
                "Sí".to_string()
            } else {
                "No".to_string()
            }
        }
        Data::DateTime(value) => value.to_string(),
        Data::DateTimeIso(value) | Data::DurationIso(value) => value.clone(),
        _ => String::new(),
    }
}

fn read_excel(path: &Path) -> Result<Table> {
    let mut workbook =
        open_workbook_auto(path).map_err(|e| format!("No se pudo abrir el archivo de Excel: {e:?}"))?;
    let range = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| "El archivo no tiene hojas.".to_string())?
        .map_err(|e| format!("No se pudo leer la hoja: {e:?}"))?;
    let base = range.start().map(|(row, _)| row as usize).unwrap_or(0);
    let mut rows: Vec<(u32, Vec<String>)> = Vec::new();
    for (index, row) in range.rows().enumerate() {
        let cells: Vec<String> = row.iter().map(cell_text).collect();
        if cells.iter().any(|value| !value.trim().is_empty()) {
            rows.push(((base + index + 1) as u32, cells));
        }
    }
    if rows.is_empty() {
        return Err("El archivo está vacío.".into());
    }
    let (_, headers) = rows.remove(0);
    Ok(Table { format: "excel", headers, rows })
}

fn read_table(path: &Path) -> Result<Table> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "csv" | "txt" => read_csv(path),
        "tsv" => read_csv(path),
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => read_excel(path),
        _ => read_excel(path).or_else(|_| read_csv(path)),
    }
}

// ---------- Conversión de valores ----------

fn normalize_number(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'))
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let dots = cleaned.matches('.').count();
    let commas = cleaned.matches(',').count();
    let normalized = match (cleaned.rfind('.'), cleaned.rfind(',')) {
        (Some(dot), Some(comma)) if comma > dot => cleaned.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => cleaned.replace(',', ""),
        (None, Some(_)) if commas > 1 => cleaned.replace(',', ""),
        (None, Some(_)) => cleaned.replace(',', "."),
        (Some(_), None) if dots > 1 => cleaned.replace('.', ""),
        _ => cleaned,
    };
    if normalized.matches('.').count() > 1 {
        return None;
    }
    Some(normalized)
}

fn parse_money(raw: &str) -> Option<i64> {
    let normalized = normalize_number(raw)?;
    money::parse(&normalized)
}

fn parse_decimal(raw: &str) -> Option<f64> {
    let normalized = normalize_number(raw)?;
    normalized.parse::<f64>().ok()
}

fn parse_bool(raw: &str) -> std::result::Result<Option<bool>, ()> {
    match normalize(raw).as_str() {
        "" => Ok(None),
        "si" | "s" | "yes" | "y" | "true" | "verdadero" | "1" | "x" | "inventariable" => Ok(Some(true)),
        "no" | "n" | "false" | "falso" | "0" | "servicio" | "ninguno" => Ok(Some(false)),
        _ => Err(()),
    }
}

fn cell_value(row: &[String], index: Option<usize>) -> Option<String> {
    index
        .and_then(|index| row.get(index))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

// ---------- Búsqueda en la base ----------

fn load_lookup(conn: &Connection) -> Result<Lookup> {
    let mut products = Vec::new();
    {
                        let mut statement = conn.prepare(
            "SELECT id, sku, barcode, name, category_id, price, cost, stock, min_stock, tax_rate, track_stock, sale_unit, wholesale_price \
             FROM products ORDER BY id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(ProductRef {
                id: row.get(0)?,
                sku: row.get(1)?,
                barcode: row.get(2)?,
                name: row.get(3)?,
                category_id: row.get(4)?,
                price: row.get(5)?,
                cost: row.get(6)?,
                stock: row.get(7)?,
                min_stock: row.get(8)?,
                tax_rate: row.get(9)?,
                track_stock: row.get(10)?,
                sale_unit: row.get::<_, Option<String>>(11)?.unwrap_or_else(|| "pz".into()),
                wholesale_price: row.get::<_, Option<i64>>(12)?.unwrap_or(0),
            })
        })?;
        for product in rows {
            products.push(product?);
        }
    }

    let mut by_sku = HashMap::new();
    let mut by_barcode = HashMap::new();
    let mut by_name = HashMap::new();
    for (index, product) in products.iter().enumerate() {
        if let Some(sku) = &product.sku {
            by_sku.insert(sku.trim().to_string(), index);
        }
        if let Some(barcode) = &product.barcode {
            by_barcode.insert(barcode.trim().to_string(), index);
        }
        by_name.entry(product.name.trim().to_lowercase()).or_insert(index);
    }

    let mut categories = HashMap::new();
    {
        let mut statement = conn.prepare("SELECT id, name FROM categories")?;
        let rows = statement.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, name) = row?;
            categories.entry(name.trim().to_lowercase()).or_insert(id);
        }
    }

    let default_tax = crate::settings::get_setting(conn, "default_tax")?
        .and_then(|value| parse_decimal(&value))
        .filter(|value| (0.0..=100.0).contains(value))
        .unwrap_or(0.0);

    Ok(Lookup { products, by_sku, by_barcode, by_name, categories, default_tax })
}

// ---------- Validación (vista previa) ----------

fn parse_row(_row_number: u32, cells: &[String], columns: &HashMap<Field, usize>, lookup: &Lookup) -> std::result::Result<PreparedRow, String> {
    let name_cell = cell_value(cells, columns.get(&Field::Name).copied());
    let sku_cell = cell_value(cells, columns.get(&Field::Sku).copied());
    let barcode_cell = cell_value(cells, columns.get(&Field::Barcode).copied());
    let category_cell = cell_value(cells, columns.get(&Field::Category).copied());
    let price_cell = cell_value(cells, columns.get(&Field::Price).copied());
    let cost_cell = cell_value(cells, columns.get(&Field::Cost).copied());
    let stock_cell = cell_value(cells, columns.get(&Field::Stock).copied());
    let min_stock_cell = cell_value(cells, columns.get(&Field::MinStock).copied());
    let tax_cell = cell_value(cells, columns.get(&Field::TaxRate).copied());
    let track_cell = cell_value(cells, columns.get(&Field::TrackStock).copied());

    let existing_index = if let Some(sku) = &sku_cell {
        lookup.by_sku.get(sku).copied()
    } else if let Some(barcode) = &barcode_cell {
        lookup.by_barcode.get(barcode).copied()
    } else if let Some(name) = &name_cell {
        lookup.by_name.get(&name.to_lowercase()).copied()
    } else {
        None
    };
    let existing = existing_index.map(|index| &lookup.products[index]);

    let name = name_cell
        .or_else(|| existing.map(|product| product.name.clone()))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Falta el nombre del producto.".to_string())?;

    let price = match &price_cell {
        Some(value) => Some(
            parse_money(value)
                .ok_or_else(|| format!("El precio «{value}» no es un número válido."))?,
        ),
        None => existing.map(|product| product.price),
    }
    .ok_or_else(|| "Falta el precio de venta del producto nuevo.".to_string())?;
    money::check(price, "El precio").map_err(|error| error.to_string())?;

    let cost = match &cost_cell {
        Some(value) => parse_money(value)
            .ok_or_else(|| format!("El costo «{value}» no es un número válido."))?,
        None => existing.map(|product| product.cost).unwrap_or(0),
    };
    money::check(cost, "El costo").map_err(|error| error.to_string())?;

    let stock_provided = match &stock_cell {
        Some(value) => Some(
            parse_decimal(value)
                .ok_or_else(|| format!("La existencia «{value}» no es un número válido."))?,
        ),
        None => None,
    };
    if let Some(value) = stock_provided {
        if !value.is_finite() || value < 0.0 || value > MAX_QTY {
            return Err("La existencia debe ser un número entre 0 y 1 000 000.".to_string());
        }
    }
    let stock = round_qty(
        stock_provided
            .unwrap_or_else(|| existing.map(|product| product.stock).unwrap_or(0.0)),
    );

    let min_stock = match &min_stock_cell {
        Some(value) => parse_decimal(value)
            .ok_or_else(|| format!("El stock mínimo «{value}» no es un número válido."))?,
        None => existing.map(|product| product.min_stock).unwrap_or(0.0),
    };
    if !min_stock.is_finite() || min_stock < 0.0 || min_stock > MAX_QTY {
        return Err("El stock mínimo debe ser un número entre 0 y 1 000 000.".to_string());
    }

    let tax_rate = match &tax_cell {
        Some(value) => parse_decimal(value)
            .ok_or_else(|| format!("El impuesto «{value}» no es un número válido."))?,
        None => existing.map(|product| product.tax_rate).unwrap_or(lookup.default_tax),
    };
    if !(0.0..=100.0).contains(&tax_rate) {
        return Err("El impuesto debe estar entre 0 y 100.".to_string());
    }

        let track_stock = match &track_cell {
        Some(value) => parse_bool(value)
            .map_err(|_| format!("«Controlar inventario» debe ser Sí o No, no «{value}».") )?
            .unwrap_or_else(|| existing.map(|product| product.track_stock).unwrap_or(true)),
        None => existing.map(|product| product.track_stock).unwrap_or(true),
    };

    let unit_cell = cell_value(cells, columns.get(&Field::SaleUnit).copied());
    let sale_unit = match unit_cell.as_deref() {
        Some(v) => {
            let n = v.trim().to_lowercase();
            let mapped = match n.as_str() {
                "kg" | "kilo" | "kilos" => "kg",
                "g" | "gr" | "gramo" | "gramos" => "g",
                "l" | "lt" | "lts" | "litro" | "litros" => "l",
                "ml" | "mililitro" | "mililitros" => "ml",
                "pz" | "pieza" | "pzas" | "piezas" | "" => "pz",
                _ => return Err(format!("Unidad \"{v}\" no válida. Usa pz, kg, g, l o ml.")),
            };
            mapped.to_string()
        }
        None => existing.map(|product| product.sale_unit.clone()).unwrap_or_else(|| "pz".into()),
    };

    let wholesale_cell = cell_value(cells, columns.get(&Field::WholesalePrice).copied());
    let wholesale_price = match &wholesale_cell {
        Some(value) => parse_money(value)
            .ok_or_else(|| format!("El precio de mayoreo «{value}» no es un número válido."))?,
        None => existing.map(|product| product.wholesale_price).unwrap_or(0),
    };
    money::check(wholesale_price, "El precio de mayoreo").map_err(|error| error.to_string())?;

    let sku = sku_cell.or_else(|| existing.and_then(|product| product.sku.clone()));
    let barcode = barcode_cell.or_else(|| existing.and_then(|product| product.barcode.clone()));

    Ok(PreparedRow {
        existing_id: existing.map(|product| product.id),
        name,
        sku,
        barcode,
        category: category_cell,
        category_keep: existing.and_then(|product| product.category_id),
        price,
        cost,
        stock,
        stock_provided: stock_provided.is_some(),
        min_stock,
        tax_rate,
        track_stock,
        sale_unit,
        wholesale_price,
    })
}

fn prepare(conn: &Connection, path: &Path) -> Result<Prepared> {
    let table = read_table(path)?;
    let lookup = load_lookup(conn)?;

    let mut columns: HashMap<Field, usize> = HashMap::new();
    let mut ignored_columns = Vec::new();
    for (index, header) in table.headers.iter().enumerate() {
        let header = header.trim();
        if header.is_empty() {
            continue;
        }
        match field_for_header(header) {
            Some(field) if !columns.contains_key(&field) => {
                columns.insert(field, index);
            }
            Some(_) => ignored_columns.push(header.to_string()),
            None => ignored_columns.push(header.to_string()),
        }
    }
    if !columns.contains_key(&Field::Name)
        && !columns.contains_key(&Field::Sku)
        && !columns.contains_key(&Field::Barcode)
    {
        return Err("El archivo no tiene una columna de nombre, SKU o código de barras.".into());
    }

    let mut rows = Vec::new();
    let mut errors: Vec<ImportRowError> = Vec::new();
    let mut errors_total = 0u32;
    let mut total_rows = 0u32;
    let mut added = 0u32;
    let mut updated = 0u32;
    let mut sample = Vec::new();
    let mut seen_keys: HashMap<String, u32> = HashMap::new();
    let mut seen_products: HashMap<i64, u32> = HashMap::new();

    for (row_number, cells) in &table.rows {
        if cells.iter().all(|value| value.trim().is_empty()) {
            continue;
        }
        total_rows += 1;

        let parsed = match parse_row(*row_number, cells, &columns, &lookup) {
            Ok(parsed) => parsed,
            Err(message) => {
                errors_total += 1;
                if errors.len() < 50 {
                    errors.push(ImportRowError { row: *row_number, message });
                }
                continue;
            }
        };

        let key = if let Some(sku) = cell_value(cells, columns.get(&Field::Sku).copied()) {
            format!("sku:{}", sku.trim().to_lowercase())
        } else if let Some(barcode) = cell_value(cells, columns.get(&Field::Barcode).copied()) {
            format!("barcode:{}", barcode.trim().to_lowercase())
        } else {
            format!("name:{}", parsed.name.to_lowercase())
        };
        let mut duplicate = None;
        if let Some(previous) = seen_keys.get(&key) {
            duplicate = Some(format!(
                "Este producto ya aparece en la fila {previous}; corrige el archivo para no importarlo dos veces."
            ));
        } else if let Some(existing_id) = parsed.existing_id {
            if let Some(previous) = seen_products.get(&existing_id) {
                duplicate = Some(format!(
                    "Esta fila actualiza el mismo producto que la fila {previous}; deja solo una."
                ));
            }
        }
        if let Some(message) = duplicate {
            errors_total += 1;
            if errors.len() < 50 {
                errors.push(ImportRowError { row: *row_number, message });
            }
            continue;
        }
        seen_keys.insert(key, *row_number);
        if let Some(existing_id) = parsed.existing_id {
            seen_products.insert(existing_id, *row_number);
        }

        let action = if parsed.existing_id.is_some() { "update" } else { "create" };
        if parsed.existing_id.is_some() {
            updated += 1;
        } else {
            added += 1;
        }
        if sample.len() < 20 {
            sample.push(CatalogPreviewRow {
                row: *row_number,
                name: parsed.name.clone(),
                action: action.to_string(),
                price: parsed.price,
            });
        }
        rows.push(parsed);
    }

    if total_rows == 0 {
        return Err("El archivo no tiene filas de productos.".into());
    }

    let preview = CatalogImportPreview {
        format: table.format.to_string(),
        headers: table.headers.clone(),
        ignored_columns,
        total_rows,
        products_added: added,
        products_updated: updated,
        errors,
        errors_total,
        sample,
    };
    Ok(Prepared { preview, rows, categories: lookup.categories })
}

// ---------- Aplicación de la importación ----------

fn ensure_category(
    conn: &Connection,
    name: &str,
    categories: &mut HashMap<String, i64>,
    report: &mut CatalogImportReport,
) -> Result<i64> {
    let key = name.trim().to_lowercase();
    if let Some(id) = categories.get(&key) {
        return Ok(*id);
    }
    conn.execute("INSERT INTO categories (name) VALUES (?1)", params![name.trim()])?;
    let id = conn.last_insert_rowid();
    categories.insert(key, id);
    report.categories_added += 1;
    Ok(id)
}

impl Pos {
    /// Lee el archivo y devuelve una vista previa sin escribir nada.
    pub fn preview_catalog_import(&self, path: &Path) -> Result<CatalogImportPreview> {
        self.admin()?;
        let conn = self.conn()?;
        Ok(prepare(&conn, path)?.preview)
    }

    /// Importa el catálogo desde CSV/XLSX. Todo o nada: si hay una sola fila con
    /// errores, no se escribe nada. `update_stock` pisa las existencias de los
    /// productos existentes (dejando su movimiento de ajuste en el kardex).
    pub fn import_catalog_from(&self, path: &Path, update_stock: bool) -> Result<CatalogImportReport> {
        let admin = self.admin()?;
        let mut conn = self.conn()?;
        let prepared = prepare(&conn, path)?;
        if prepared.preview.errors_total > 0 {
            let first = prepared
                .preview
                .errors
                .first()
                .map(|error| format!(" Fila {}: {}", error.row, error.message))
                .unwrap_or_default();
            return Err(format!(
                "No se importó nada: hay {} fila(s) con errores. Corrige el archivo y vuelve a intentarlo.{first}",
                prepared.preview.errors_total
            )
            .into());
        }

        let mut report = CatalogImportReport {
            rows_read: prepared.preview.total_rows,
            ..Default::default()
        };
        let mut categories = prepared.categories;
        let tx = conn.transaction()?;

        for row in prepared.rows {
            let category_id = match &row.category {
                Some(name) => Some(ensure_category(&tx, name, &mut categories, &mut report)?),
                None => row.category_keep,
            };

            match row.existing_id {
                None => {
                    let stock = if row.track_stock { row.stock } else { 0.0 };
                    tx.execute(
                        "INSERT INTO products (sku, barcode, name, category_id, price, cost, stock, min_stock, \
                         tax_rate, track_stock, active, sale_unit, wholesale_price) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,1,?11,?12)",
                        params![
                            row.sku,
                            row.barcode,
                            row.name,
                            category_id,
                            row.price,
                            row.cost,
                            stock,
                            row.min_stock,
                            row.tax_rate,
                            row.track_stock,
                            row.sale_unit,
                            row.wholesale_price
                        ],
                    )?;
                    let id = tx.last_insert_rowid();
                    if stock > 0.0 {
                        tx.execute(
                            "INSERT INTO stock_movements (product_id, user_id, kind, quantity, note) \
                             VALUES (?1, ?2, 'initial', ?3, 'Importado desde archivo')",
                            params![id, admin.id, stock],
                        )?;
                    }
                    report.products_added += 1;
                }
                Some(id) => {
                    tx.execute(
                        "UPDATE products SET sku=?1, barcode=?2, name=?3, category_id=?4, price=?5, cost=?6, \
                         min_stock=?7, tax_rate=?8, track_stock=?9, sale_unit=?10, wholesale_price=?11 WHERE id=?12",
                        params![
                            row.sku,
                            row.barcode,
                            row.name,
                            category_id,
                            row.price,
                            row.cost,
                            row.min_stock,
                            row.tax_rate,
                            row.track_stock,
                            row.sale_unit,
                            row.wholesale_price,
                            id
                        ],
                    )?;

                    if update_stock && row.stock_provided && row.track_stock {
                        let current: f64 =
                            tx.query_row("SELECT stock FROM products WHERE id = ?1", params![id], |r| r.get(0))?;
                        let target = round_qty(row.stock);
                        let delta = round_qty(target - current);
                        if delta.abs() > 0.000001 {
                            tx.execute(
                                "UPDATE products SET stock = ?1 WHERE id = ?2",
                                params![target, id],
                            )?;
                            tx.execute(
                                "INSERT INTO stock_movements (product_id, user_id, kind, quantity, note) \
                                 VALUES (?1, ?2, 'adjustment', ?3, 'Importado desde archivo')",
                                params![id, admin.id, delta],
                            )?;
                            report.stock_updated += 1;
                        }
                    }
                    report.products_updated += 1;
                }
            }
        }

        let file_name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("archivo");
        audit(
            &tx,
            Some(&admin),
            "catalog.import",
            &format!(
                "{file_name}: +{} productos, {} actualizados, +{} categorías, {} existencias ajustadas",
                report.products_added, report.products_updated, report.categories_added, report.stock_updated
            ),
        )?;
        tx.commit()?;
        Ok(report)
    }

    // ---------- Exportación ----------

    /// Exporta el catálogo activo a `.xlsx` (si la extensión es xlsx) o a CSV.
    /// Devuelve cuántos productos se escribieron.
    pub fn export_catalog_to(&self, path: &Path) -> Result<u32> {
        let admin = self.admin()?;
        let conn = self.conn()?;
        let products = load_export_products(&conn)?;
        if is_xlsx(path) {
            write_xlsx(path, &products, false)?;
        } else {
            write_csv(path, &products, false)?;
        }
        audit(&conn, Some(&admin), "catalog.export", &path.display().to_string())?;
        Ok(products.len() as u32)
    }

    /// Escribe una plantilla vacía (solo encabezados) en CSV o Excel.
    pub fn write_catalog_template(&self, path: &Path) -> Result<()> {
        let admin = self.admin()?;
        let conn = self.conn()?;
        let empty: Vec<ExportProduct> = Vec::new();
        if is_xlsx(path) {
            write_xlsx(path, &empty, true)?;
        } else {
            write_csv(path, &empty, true)?;
        }
        audit(&conn, Some(&admin), "catalog.template", &path.display().to_string())?;
        Ok(())
    }
}

fn load_export_products(conn: &Connection) -> Result<Vec<ExportProduct>> {
        let mut statement = conn.prepare(
        "SELECT p.name, COALESCE(p.sku, ''), COALESCE(p.barcode, ''), COALESCE(c.name, ''), \
         p.price, p.cost, p.stock, p.min_stock, p.tax_rate, p.track_stock, p.sale_unit, p.wholesale_price \
         FROM products p LEFT JOIN categories c ON c.id = p.category_id \
         WHERE p.active = 1 ORDER BY p.name COLLATE NOCASE",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(ExportProduct {
            name: row.get(0)?,
            sku: row.get(1)?,
            barcode: row.get(2)?,
            category: row.get(3)?,
            price: row.get(4)?,
            cost: row.get(5)?,
            stock: row.get(6)?,
            min_stock: row.get(7)?,
            tax_rate: row.get(8)?,
            track_stock: row.get(9)?,
            sale_unit: row.get::<_, Option<String>>(10)?.unwrap_or_else(|| "pz".into()),
            wholesale_price: row.get::<_, Option<i64>>(11)?.unwrap_or(0),
        })
    })?;
    let mut products = Vec::new();
    for product in rows {
        products.push(product?);
    }
    Ok(products)
}

fn is_xlsx(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case("xlsx"))
        .unwrap_or(false)
}

fn fmt_qty(value: f64) -> String {
    let value = round_qty(value);
    if (value - value.trunc()).abs() < 0.000001 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn fmt_rate(value: f64) -> String {
    if (value - value.trunc()).abs() < 0.000001 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn csv_row(product: &ExportProduct) -> [String; 12] {
    [
        product.name.clone(),
        product.sku.clone(),
        product.barcode.clone(),
        product.category.clone(),
        money::fmt(product.price).replace('.', ","),
        money::fmt(product.cost).replace('.', ","),
        fmt_qty(product.stock).replace('.', ","),
        fmt_qty(product.min_stock).replace('.', ","),
        fmt_rate(product.tax_rate).replace('.', ","),
        if product.track_stock { "Sí".to_string() } else { "No".to_string() },
        product.sale_unit.clone(),
        format!("{:.2}", product.wholesale_price as f64 / 100.0),
    ]
}

fn write_csv(path: &Path, products: &[ExportProduct], template: bool) -> Result<()> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(b';')
        .terminator(csv::Terminator::CRLF)
        .from_writer(Vec::new());
    writer
        .write_record(HEADERS)
        .map_err(|e| format!("No se pudo generar el CSV: {e}"))?;
    if !template {
        for product in products {
            writer
                .write_record(csv_row(product))
                .map_err(|e| format!("No se pudo generar el CSV: {e}"))?;
        }
    }
    let data = writer
        .into_inner()
        .map_err(|e| format!("No se pudo generar el CSV: {e}"))?;
    let mut output = Vec::with_capacity(data.len() + 3);
    output.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    output.extend_from_slice(&data);
    std::fs::write(path, output)?;
    Ok(())
}

fn xlsx_error(error: XlsxError) -> String {
    format!("No se pudo generar el Excel: {error}")
}

fn write_xlsx(path: &Path, products: &[ExportProduct], template: bool) -> Result<()> {
    let mut workbook = Workbook::new();
    {
        let worksheet = workbook.add_worksheet();
        worksheet.set_name("Inventario").map_err(xlsx_error)?;
        let bold = Format::new().set_bold();
        for (column, header) in HEADERS.iter().enumerate() {
            worksheet
                .write_string_with_format(0, column as u16, *header, &bold)
                .map_err(xlsx_error)?;
        }
        if !template {
            for (index, product) in products.iter().enumerate() {
                let row = (index + 1) as u32;
                worksheet.write_string(row, 0, &product.name).map_err(xlsx_error)?;
                worksheet.write_string(row, 1, &product.sku).map_err(xlsx_error)?;
                worksheet.write_string(row, 2, &product.barcode).map_err(xlsx_error)?;
                worksheet.write_string(row, 3, &product.category).map_err(xlsx_error)?;
                worksheet
                    .write_number(row, 4, product.price as f64 / 100.0)
                    .map_err(xlsx_error)?;
                worksheet
                    .write_number(row, 5, product.cost as f64 / 100.0)
                    .map_err(xlsx_error)?;
                worksheet.write_number(row, 6, product.stock).map_err(xlsx_error)?;
                worksheet.write_number(row, 7, product.min_stock).map_err(xlsx_error)?;
                worksheet.write_number(row, 8, product.tax_rate).map_err(xlsx_error)?;
                worksheet.write_boolean(row, 9, product.track_stock).map_err(xlsx_error)?;
                worksheet.write_string(row, 10, &product.sale_unit).map_err(xlsx_error)?;
                worksheet
                    .write_number(row, 11, product.wholesale_price as f64 / 100.0)
                    .map_err(xlsx_error)?;
            }
        }
        for (column, width) in [34.0, 18.0, 20.0, 22.0, 12.0, 12.0, 12.0, 14.0, 12.0, 20.0, 14.0, 14.0]
            .iter()
            .enumerate()
        {
            worksheet
                .set_column_width(column as u16, *width)
                .map_err(xlsx_error)?;
        }
    }
    if template {
        let instructions = workbook.add_worksheet();
        instructions.set_name("Instrucciones").map_err(xlsx_error)?;
        instructions.set_column_width(0, 110.0).map_err(xlsx_error)?;
        for (index, line) in INSTRUCTIONS.iter().enumerate() {
            instructions
                .write_string(index as u32, 0, *line)
                .map_err(xlsx_error)?;
        }
    }
    workbook.save(path).map_err(|e| format!("No se pudo guardar el Excel: {e}"))?;
    Ok(())
}
