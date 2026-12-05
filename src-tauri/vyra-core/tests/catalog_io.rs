//! Importación/exportación del catálogo en CSV y Excel: vista previa, fusión por
//! SKU/código/nombre, existencias protegidas y kardex coherente.

mod common;

use common::*;
use std::path::PathBuf;
use vyra_core::*;

fn write_file(env: &Env, name: &str, contents: &[u8]) -> PathBuf {
    let path = env.dir.path().join(name);
    std::fs::write(&path, contents).unwrap();
    path
}

fn stock_movements(env: &Env, product_id: i64) -> Vec<(String, f64)> {
    let conn = env.raw();
    let mut stmt = conn
        .prepare("SELECT kind, quantity FROM stock_movements WHERE product_id = ?1 ORDER BY id")
        .unwrap();
    let rows = stmt
        .query_map([product_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    rows.map(|row| row.unwrap()).collect()
}

#[test]
fn importa_csv_espanol_con_punto_y_coma_y_coma_decimal() {
    let env = install();
    let path = write_file(
        &env,
        "inventario.csv",
        "Nombre;SKU;Código de barras;Categoría;Precio;Costo;Existencia;Stock mínimo;Impuesto (%);Controlar inventario\n\
         Café molido;CAF-1;7501234567890;Bebidas;125,50;80,00;12;3;16;Sí\n\
         Servicio de molienda;;;Servicios;25,00;;;0;16;No\n"
            .as_bytes(),
    );

    let preview = env.pos.preview_catalog_import(&path).unwrap();
    assert_eq!(preview.format, "csv");
    assert_eq!(preview.total_rows, 2);
    assert_eq!(preview.products_added, 2);
    assert_eq!(preview.products_updated, 0);
    assert_eq!(preview.errors_total, 0, "{:?}", preview.errors);

    let report = env.pos.import_catalog_from(&path, false).unwrap();
    assert_eq!(report.rows_read, 2);
    assert_eq!(report.products_added, 2);
    assert_eq!(report.categories_added, 2);
    assert_eq!(report.stock_updated, 0);

    let products = env.pos.list_products(None, true).unwrap();
    let coffee = products.iter().find(|p| p.name == "Café molido").unwrap();
    assert_eq!(coffee.price, c(125.50));
    assert_eq!(coffee.cost, c(80.0));
    assert_eq!(coffee.stock, 12.0);
    assert_eq!(coffee.min_stock, 3.0);
    assert_eq!(coffee.sku.as_deref(), Some("CAF-1"));
    assert_eq!(coffee.barcode.as_deref(), Some("7501234567890"));
    assert!(coffee.track_stock);

    let service = products.iter().find(|p| p.name == "Servicio de molienda").unwrap();
    assert_eq!(service.price, c(25.0));
    assert_eq!(service.stock, 0.0);
    assert!(!service.track_stock);

    assert_consistent(&env.pos);
}

#[test]
fn importa_csv_con_comas_y_encabezados_en_ingles() {
    let env = install();
    let path = write_file(
        &env,
        "inventory.csv",
        b"Name,Barcode,Price,Stock,Category\nTea,123456,10.50,4,Drinks\n",
    );

    let preview = env.pos.preview_catalog_import(&path).unwrap();
    assert_eq!(preview.format, "csv");
    assert_eq!(preview.ignored_columns, Vec::<String>::new());
    assert_eq!(preview.total_rows, 1);

    env.pos.import_catalog_from(&path, false).unwrap();
    let tea = env
        .pos
        .list_products(None, true)
        .unwrap()
        .into_iter()
        .find(|p| p.name == "Tea")
        .unwrap();
    assert_eq!(tea.price, c(10.50));
    assert_eq!(tea.stock, 4.0);
    assert_eq!(tea.category_name.as_deref(), Some("Drinks"));
    assert_consistent(&env.pos);
}

#[test]
fn importa_csv_guardado_en_windows_1252() {
    let env = install();
    // Excel en español a veces guarda sin BOM en Windows-1252: 0xE9 es «é».
    let path = write_file(
        &env,
        "viejo.csv",
        b"Nombre;Categoria;Precio\r\nCaf\xe9 con leche;Abarrotes;18,00\r\n",
    );

    let preview = env.pos.preview_catalog_import(&path).unwrap();
    assert_eq!(preview.errors_total, 0);
    env.pos.import_catalog_from(&path, false).unwrap();

    let product = env
        .pos
        .list_products(None, true)
        .unwrap()
        .into_iter()
        .find(|p| p.name == "Café con leche")
        .unwrap();
    assert_eq!(product.price, c(18.0));
}

#[test]
fn una_fila_invalida_bloquea_toda_la_importacion() {
    let env = install();
    product(&env.pos, "Leche", 20.0, 10.0, 5.0);
    let before = env.count("products");

    let path = write_file(
        &env,
        "inventario.csv",
        b"Nombre;Precio;Existencia\nPan;15,00;3\nSin precio;;2\n",
    );

    let preview = env.pos.preview_catalog_import(&path).unwrap();
    assert_eq!(preview.total_rows, 2);
    assert_eq!(preview.errors_total, 1);
    assert_eq!(preview.errors[0].row, 3);
    assert!(preview.errors[0].message.contains("precio"));

    let error = env.pos.import_catalog_from(&path, false).unwrap_err();
    assert!(error.to_string().contains("No se importó nada"), "{error}");
    assert_eq!(env.count("products"), before, "no debe haberse creado nada");
}

#[test]
fn detecta_el_mismo_producto_repetido_en_el_archivo() {
    let env = install();
    let path = write_file(
        &env,
        "inventario.csv",
        b"Nombre;SKU;Precio\nAgua;AGUA-1;10,00\nAgua otra vez;AGUA-1;12,00\n",
    );

    let preview = env.pos.preview_catalog_import(&path).unwrap();
    assert_eq!(preview.total_rows, 2);
    assert_eq!(preview.errors_total, 1);
    assert_eq!(preview.errors[0].row, 3);
    assert!(preview.errors[0].message.contains("fila 2"));
    assert_eq!(preview.products_added, 1);

    assert!(env.pos.import_catalog_from(&path, false).is_err());
    assert_eq!(env.count("products"), 0);
}

#[test]
fn fusiona_por_sku_sin_pisar_existencias_y_solo_las_actualiza_si_se_pide() {
    let env = install();
    let id = product(&env.pos, "Leche", 20.0, 10.0, 5.0);
    let path = write_file(
        &env,
        "inventario.csv",
        "Nombre;SKU;Precio;Costo;Existencia;Categoría\n\
         Leche entera;LECHE;22,00;11,00;99;Lácteos\n"
            .as_bytes(),
    );

    let preview = env.pos.preview_catalog_import(&path).unwrap();
    assert_eq!(preview.products_added, 0);
    assert_eq!(preview.products_updated, 1);
    assert_eq!(preview.sample[0].action, "update");

    // Por defecto las existencias del producto existente NO se tocan.
    let report = env.pos.import_catalog_from(&path, false).unwrap();
    assert_eq!(report.products_updated, 1);
    assert_eq!(report.stock_updated, 0);

    let updated = find(&env.pos, id);
    assert_eq!(updated.name, "Leche entera");
    assert_eq!(updated.price, c(22.0));
    assert_eq!(updated.cost, c(11.0));
    assert_eq!(updated.stock, 5.0, "la existencia no debe cambiar");
    assert_eq!(updated.category_name.as_deref(), Some("Lácteos"));
    assert_eq!(stock_movements(&env, id), vec![("initial".to_string(), 5.0)]);
    assert_consistent(&env.pos);

    // Con la opción marcada sí se pisa, dejando el ajuste en el kardex.
    let report = env.pos.import_catalog_from(&path, true).unwrap();
    assert_eq!(report.stock_updated, 1);
    assert_eq!(stock_of(&env.pos, id), 99.0);
    let movements = stock_movements(&env, id);
    assert_eq!(movements.len(), 2);
    assert_eq!(movements[1].0, "adjustment");
    assert_eq!(movements[1].1, 94.0);
    assert_consistent(&env.pos);
}

#[test]
fn fusiona_por_codigo_de_barras_y_por_nombre() {
    let env = install();
    let by_code = env
        .pos
        .save_product(ProductInput {
            id: None,
            sku: None,
            barcode: Some("750999".into()),
            name: "Refresco".into(),
            price: c(15.0),
            cost: c(9.0),
            stock: 4.0,
            min_stock: 1.0,
            tax_rate: 16.0,
            track_stock: true,
            active: true,
            ..Default::default()
        })
        .unwrap();
    let by_name = product(&env.pos, "Galletas", 12.0, 7.0, 2.0);

    let path = write_file(
        &env,
        "inventario.csv",
        "Nombre;SKU;Código de barras;Precio\n\
         Refresco de cola;;750999;17,50\n\
         Galletas;;;13,00\n"
            .as_bytes(),
    );

    let preview = env.pos.preview_catalog_import(&path).unwrap();
    assert_eq!(preview.products_added, 0);
    assert_eq!(preview.products_updated, 2);
    assert_eq!(preview.errors_total, 0);

    env.pos.import_catalog_from(&path, false).unwrap();
    assert_eq!(find(&env.pos, by_code).name, "Refresco de cola");
    assert_eq!(find(&env.pos, by_code).price, c(17.50));
    // La fila sin SKU pero con nombre coincidente fusiona el producto existente.
    // Como ahora trae código de barras, se conserva el SKU que ya tenía.
    assert_eq!(find(&env.pos, by_name).price, c(13.0));
    assert_consistent(&env.pos);
}

#[test]
fn exportar_y_reimportar_csv_actualiza_los_mismos_productos() {
    let env = install();
    product(&env.pos, "Café", 125.50, 80.0, 12.0);
    product(&env.pos, "Azúcar 1 kg", 28.90, 20.0, 6.0);

    let csv = env.dir.path().join("exportado.csv");
    let count = env.pos.export_catalog_to(&csv).unwrap();
    assert_eq!(count, 2);
    assert!(csv.exists());

    let preview = env.pos.preview_catalog_import(&csv).unwrap();
    assert_eq!(preview.total_rows, 2);
    assert_eq!(preview.products_added, 0);
    assert_eq!(preview.products_updated, 2);
    assert_eq!(preview.errors_total, 0);

    let report = env.pos.import_catalog_from(&csv, false).unwrap();
    assert_eq!(report.products_updated, 2);
    assert_eq!(report.stock_updated, 0);
    assert_consistent(&env.pos);
}

#[test]
fn exporta_y_lee_excel_xlsx() {
    let env = install();
    product(&env.pos, "Café", 125.50, 80.0, 12.0);
    product(&env.pos, "Azúcar", 28.90, 20.0, 6.0);

    let xlsx = env.dir.path().join("inventario.xlsx");
    assert_eq!(env.pos.export_catalog_to(&xlsx).unwrap(), 2);
    assert!(xlsx.exists());

    let preview = env.pos.preview_catalog_import(&xlsx).unwrap();
    assert_eq!(preview.format, "excel");
    assert_eq!(preview.total_rows, 2);
    assert_eq!(preview.products_added, 0);
    assert_eq!(preview.products_updated, 2);
    assert_eq!(preview.errors_total, 0, "{:?}", preview.errors);

    let template = env.dir.path().join("plantilla.xlsx");
    env.pos.write_catalog_template(&template).unwrap();
    assert!(template.exists());

    // La plantilla solo trae encabezados: se detecta que no hay productos.
    let error = env.pos.preview_catalog_import(&template).unwrap_err();
    assert!(error.to_string().contains("no tiene filas"), "{error}");
}

#[test]
fn genera_plantilla_csv_reconocible() {
    let env = install();
    let template = env.dir.path().join("plantilla.csv");
    env.pos.write_catalog_template(&template).unwrap();

    let bytes = std::fs::read(&template).unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF], "debe empezar con BOM UTF-8");

    let error = env.pos.preview_catalog_import(&template).unwrap_err();
    assert!(error.to_string().contains("no tiene filas"), "{error}");
}

#[test]
fn un_cajero_no_puede_importar_ni_exportar() {
    let env = install();
    let path = write_file(&env, "inventario.csv", b"Nombre;Precio\nPan;15,00\n");
    cashier(&env.pos);

    denied!(env.pos.preview_catalog_import(&path), "previsualizar importación");
    denied!(env.pos.import_catalog_from(&path, false), "importar catálogo");
    denied!(
        env.pos.export_catalog_to(&env.dir.path().join("salida.csv")),
        "exportar catálogo"
    );
    denied!(
        env.pos.write_catalog_template(&env.dir.path().join("plantilla.csv")),
        "generar plantilla"
    );
}
