import {
  Banner,
  Checkbox,
  DataTable,
  Field,
  FormActions,
  Modal,
  Page,
  PageHeader,
} from "../../components";
import type { Column } from "../../components";
import { fmtQty, isDecimalUnit, num, suggestSku, unitLabel } from "../../lib";
import type { PackagingType, Product, SaleUnit } from "../../types";
import { importBlockedReason, previewSummary } from "./catalog";
import type { ProductsModel } from "./useProducts";
import { useProducts } from "./useProducts";

function ProductForm({ model }: { model: ProductsModel }) {
  if (!model.form) return null;
  const form = model.form;

  const isPack = form.packagingType !== "unit";
  const packLabel = form.packagingType === "box" ? "caja" : "paquete";
  const unitName = unitLabel(form.saleUnit);
  const stepValue = isDecimalUnit(form.saleUnit) ? "0.001" : "1";

  return (
    <Modal
      title={form.id ? "Editar producto" : "Nuevo producto"}
      onClose={model.closeForm}
      wide
    >
      <form onSubmit={model.submit} className="product-form-layout">
        <section className="form-section">
          <h4 className="form-section-title">1. Identificación del producto</h4>
          <div className="form-grid-3">
            <Field label="Nombre del producto *" className="span-2">
              <input
                className="input"
                required
                autoFocus
                placeholder="Ej. Refresco Cola 600 ml"
                value={form.name}
                onChange={(e) => model.set("name", e.target.value)}
              />
            </Field>

            <Field label="Categoría">
              <select
                className="input"
                value={form.categoryId}
                onChange={(e) => model.set("categoryId", e.target.value)}
              >
                <option value="">Sin categoría</option>
                {model.categories.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </Field>

            <Field label="Código de barras" hint="Escanea o escribe el código del empaque.">
              <input
                className="input"
                placeholder="750..."
                value={form.barcode}
                onChange={(e) => model.set("barcode", e.target.value)}
              />
            </Field>

            <Field
              label="SKU interno"
              hint="Opcional. Si lo dejas vacío, el sistema genera uno."
              className="span-2"
            >
              <input
                className="input"
                value={form.sku}
                onChange={(e) => model.set("sku", e.target.value)}
                placeholder={form.name.trim() ? suggestSku(form.name) : "Auto (ej. RE-CO-600M)"}
              />
            </Field>
          </div>
        </section>

        <section className="form-section">
          <h4 className="form-section-title">2. Unidad y presentación</h4>
          <div className="form-grid-3">
            <Field label="Unidad de medida">
              <select
                className="input"
                value={form.saleUnit}
                onChange={(e) => model.set("saleUnit", e.target.value as SaleUnit)}
              >
                <option value="pz">Pieza (pz)</option>
                <option value="kg">Kilo (kg)</option>
                <option value="g">Gramo (g)</option>
                <option value="l">Litro (L)</option>
                <option value="ml">Mililitro (ml)</option>
              </select>
            </Field>

            <Field label="Presentación de venta" hint="Solo informativo; el stock se controla en la unidad.">
              <select
                className="input"
                value={form.packagingType}
                onChange={(e) => {
                  const next = e.target.value as PackagingType;
                  model.set("packagingType", next);
                  if (next === "unit") model.set("packSize", "1");
                  else if (!form.packSize || num(form.packSize) <= 1) {
                    model.set("packSize", next === "box" ? "24" : "6");
                  }
                }}
              >
                <option value="unit">Unidad suelta</option>
                <option value="pack">Paquete</option>
                <option value="box">Caja</option>
              </select>
            </Field>

            {isPack ? (
              <Field
                label={`Contenido por ${packLabel} (${unitName})`}
                hint={`Referencia: 1 ${packLabel} = ${form.packSize || 1} ${unitName}.`}
              >
                <input
                  className="input"
                  type="number"
                  min="1"
                  step={stepValue}
                  value={form.packSize}
                  onChange={(e) => model.set("packSize", e.target.value)}
                />
              </Field>
            ) : (
              <div className="unit-summary-badge">
                <span className="muted">Se vende y descuenta por:</span>
                <strong>{unitName} suelta</strong>
              </div>
            )}
          </div>
        </section>

        <section className="form-section">
          <h4 className="form-section-title">3. Precios y control de stock</h4>
          <div className="form-grid-4">
            <Field label="Precio menudeo *" hint={`Con IVA, por ${unitName}.`}>
              <input
                className="input"
                required
                type="number"
                min="0"
                step="0.01"
                placeholder="0.00"
                value={form.price}
                onChange={(e) => model.set("price", e.target.value)}
              />
            </Field>

            <Field label="Precio mayoreo" hint="Opcional para ventas por volumen.">
              <input
                className="input"
                type="number"
                min="0"
                step="0.01"
                placeholder="0.00"
                value={form.wholesalePrice}
                onChange={(e) => model.set("wholesalePrice", e.target.value)}
              />
            </Field>

            <Field
              label="Costo compra"
              hint={model.margin !== null ? `Margen: ${model.margin.toFixed(1)}%` : "Para calcular utilidad."}
            >
              <input
                className="input"
                type="number"
                min="0"
                step="0.01"
                placeholder="0.00"
                value={form.cost}
                onChange={(e) => model.set("cost", e.target.value)}
              />
            </Field>

            <Field label="Impuesto (%)">
              <input
                className="input"
                type="number"
                min="0"
                max="100"
                step="0.01"
                value={form.taxRate}
                onChange={(e) => model.set("taxRate", e.target.value)}
              />
            </Field>
          </div>

          <div className="form-grid-3 product-stock-row">
            <Field label={`Stock mínimo (${unitName})`} hint="Alerta cuando baje de esta cantidad.">
              <input
                className="input"
                type="number"
                min="0"
                step={stepValue}
                disabled={!form.trackStock}
                value={form.minStock}
                onChange={(e) => model.set("minStock", e.target.value)}
              />
            </Field>

            {!form.id && form.trackStock ? (
              <Field label={`Existencia inicial (${unitName})`}>
                <input
                  className="input"
                  type="number"
                  min="0"
                  step={stepValue}
                  value={form.stock}
                  onChange={(e) => model.set("stock", e.target.value)}
                />
              </Field>
            ) : (
              form.id && (
                <div className="unit-summary-badge">
                  <span className="muted">Ajuste de existencias:</span>
                  <span>Usa la sección «Inventario»</span>
                </div>
              )
            )}

            <div className="checks-column">
              <Checkbox
                label="Controlar inventario (desmarca para servicios)"
                checked={form.trackStock}
                onChange={(v) => model.set("trackStock", v)}
              />
              <Checkbox
                label="Producto activo en caja"
                checked={form.active}
                onChange={(v) => model.set("active", v)}
              />
            </div>
          </div>
        </section>

        <FormActions className="form-footer-sticky">
          <button type="button" className="btn" onClick={model.closeForm}>
            Cancelar
          </button>
          <button type="submit" className="btn primary">
            {form.id ? "Guardar cambios" : "Crear producto"}
          </button>
        </FormActions>
      </form>
    </Modal>
  );
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

function CatalogModal({ model }: { model: ProductsModel }) {
  const io = model.catalog;
  const blocked = importBlockedReason(io.preview);
  return (
    <Modal title="Inventario en Excel o CSV" onClose={io.close} wide>
      <section className="catalog-section">
        <h4>Importar productos</h4>
        <p className="muted">
          Carga un archivo con columnas como Nombre, SKU, Código de barras, Categoría,
          Precio, Costo, Existencia, Stock mínimo e Impuesto. VYRA lo revisa antes de
          guardar nada y te muestra las filas que hay que corregir.
        </p>
        <div className="toolbar">
          <button className="btn" onClick={io.pickFile} disabled={io.busy}>
            {io.preview ? "Elegir otro archivo…" : "Elegir archivo…"}
          </button>
          {io.path && <span className="muted catalog-file">{fileName(io.path)}</span>}
        </div>

        {io.preview && (
          <>
            <p className="catalog-summary">{previewSummary(io.preview)}</p>
            {io.preview.ignoredColumns.length > 0 && (
              <p className="muted">Se ignoran estas columnas: {io.preview.ignoredColumns.join(", ")}.</p>
            )}
            {io.preview.errors.length > 0 && (
              <div className="banner">
                <strong>
                  {io.preview.errorsTotal} fila(s) con errores: no se importará nada hasta corregirlas.
                </strong>
                <ul className="list catalog-errors">
                  {io.preview.errors.map((error) => (
                    <li key={error.row}>
                      <span>Fila {error.row}</span>
                      <span className="muted">{error.message}</span>
                    </li>
                  ))}
                </ul>
                {io.preview.errorsTotal > io.preview.errors.length && (
                  <p className="muted">
                    …y {io.preview.errorsTotal - io.preview.errors.length} error(es) más.
                  </p>
                )}
              </div>
            )}
            <div className="checks">
              <Checkbox
                label="También actualizar las existencias de productos que ya existen"
                checked={io.updateStock}
                onChange={io.setUpdateStock}
              />
            </div>
            <p className="muted">
              Si lo dejas desmarcado, la existencia de un producto existente no se toca;
              solo se actualizan sus datos. Los cambios de existencia quedan en el kardex.
            </p>
            {blocked && <p className="muted">{blocked}</p>}
            <FormActions>
              <button className="btn" onClick={io.close} disabled={io.busy}>
                Cancelar
              </button>
              <button className="btn primary" onClick={io.applyImport} disabled={io.busy || blocked !== null}>
                Importar
              </button>
            </FormActions>
          </>
        )}
      </section>

      <section className="catalog-section">
        <h4>Exportar o descargar plantilla</h4>
        <p className="muted">
          Exporta tu catálogo actual o una plantilla vacía con los encabezados correctos.
          El CSV se abre bien en Excel en español.
        </p>
        <div className="toolbar">
          <button className="btn" onClick={() => io.exportCatalog("xlsx")} disabled={io.busy}>
            Exportar Excel
          </button>
          <button className="btn" onClick={() => io.exportCatalog("csv")} disabled={io.busy}>
            Exportar CSV
          </button>
          <button className="btn" onClick={() => io.downloadTemplate("xlsx")} disabled={io.busy}>
            Plantilla Excel
          </button>
          <button className="btn" onClick={() => io.downloadTemplate("csv")} disabled={io.busy}>
            Plantilla CSV
          </button>
        </div>
      </section>
    </Modal>
  );
}

const columns = (model: ProductsModel): Column<Product>[] => [
  { key: "name", header: "Producto", render: (p) => p.name },
  {
    key: "code",
    header: "SKU / Código",
    className: "muted",
    render: (p) => [p.sku, p.barcode].filter(Boolean).join(" · ") || "—",
  },
  { key: "category", header: "Categoría", render: (p) => p.categoryName ?? "—" },
  { key: "price", header: "Precio", className: "num", headerClassName: "num", render: (p) => model.money(p.price) },
  { key: "cost", header: "Costo", className: "num muted", headerClassName: "num", render: (p) => model.money(p.cost) },
  {
    key: "stock",
    header: "Stock",
    className: "num",
    headerClassName: "num",
    cellClass: (p) => (p.trackStock && p.stock <= p.minStock ? "warn" : undefined),
    render: (p) => (p.trackStock ? `${fmtQty(p.stock)} ${unitLabel(p.saleUnit)}` : "—"),
  },
  {
    key: "actions",
    header: "",
    className: "actions",
    render: (p) => (
      <div className="row-inline">
        <button className="btn small" onClick={() => model.setForm(model.edit(p))}>Editar</button>
        <button className="btn small danger" onClick={() => model.remove(p)}>Baja</button>
      </div>
    ),
  },
];

export default function Products() {
  const base = useProducts();
  const model: ProductsModel = { ...base, closeForm: () => base.setForm(null) };

  return (
    <Page>
      <PageHeader
        title="Productos"
        actions={
          <div className="toolbar">
            <input
              className="input search"
              placeholder="Buscar por nombre, SKU o código…"
              value={model.search}
              onChange={(e) => model.setSearch(e.target.value)}
            />
            <label className="check muted">
              <input
                type="checkbox"
                checked={model.showInactive}
                onChange={(e) => model.setShowInactive(e.target.checked)}
              />
              Ver inactivos
            </label>
            <button className="btn" onClick={model.catalog.openModal}>Excel / CSV</button>
            <button className="btn" onClick={model.addCategory}>+ Categoría</button>
            <button className="btn primary" onClick={() => model.setForm(model.openNew())}>+ Producto</button>
          </div>
        }
      />

      <Banner>
        ¿Tienes tu lista en Excel?{" "}
        <button className="link-btn" onClick={model.catalog.openModal}>Impórtala aquí</button>. También puedes
        descargar una plantilla con las columnas correctas.
      </Banner>

      <DataTable
        title="Catálogo"
        columns={columns(model)}
        rows={model.products}
        rowKey={(p) => p.id}
        empty="Aún no hay productos."
      />

      {model.form && <ProductForm model={model} />}
      {model.catalog.modal && <CatalogModal model={model} />}
    </Page>
  );
}
