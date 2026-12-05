import type { Column } from "../../components";
import {
  Checkbox,
  DataTable,
  Empty,
  Field,
  FormActions,
  Modal,
  Page,
  PageHeader,
} from "../../components";
import { fmtQty } from "../../lib";
import type { Product } from "../../types";
import { importBlockedReason, previewSummary } from "./catalog";
import type { ProductsModel } from "./useProducts";
import { useProducts } from "./useProducts";

function ProductForm({ model }: { model: ProductsModel }) {
  if (!model.form) return null;
  const form = model.form;
  return (
    <Modal
      title={form.id ? "Editar producto" : "Nuevo producto"}
      onClose={model.closeForm}
      wide
    >
      <form onSubmit={model.submit} className="form-grid">
        <Field label="Nombre *">
          <input
            className="input"
            required
            autoFocus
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
        <Field label="SKU">
          <input
            className="input"
            value={form.sku}
            onChange={(e) => model.set("sku", e.target.value)}
          />
        </Field>
        <Field label="Código de barras">
          <input
            className="input"
            value={form.barcode}
            onChange={(e) => model.set("barcode", e.target.value)}
          />
        </Field>
        <Field label="Precio de venta (con impuesto) *">
          <input
            className="input"
            required
            type="number"
            min="0"
            step="any"
            value={form.price}
            onChange={(e) => model.set("price", e.target.value)}
          />
        </Field>
        <Field
          label="Costo"
          hint={
            model.margin !== null
              ? `Margen aprox.: ${model.margin.toFixed(1)}%`
              : undefined
          }
        >
          <input
            className="input"
            type="number"
            min="0"
            step="any"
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
            step="any"
            value={form.taxRate}
            onChange={(e) => model.set("taxRate", e.target.value)}
          />
        </Field>
        <Field label="Stock mínimo (alerta)">
          <input
            className="input"
            type="number"
            min="0"
            step="any"
            value={form.minStock}
            onChange={(e) => model.set("minStock", e.target.value)}
          />
        </Field>
        {!form.id && form.trackStock && (
          <Field label="Existencia inicial">
            <input
              className="input"
              type="number"
              min="0"
              step="any"
              value={form.stock}
              onChange={(e) => model.set("stock", e.target.value)}
            />
          </Field>
        )}
        <div className="checks">
          <Checkbox
            label="Controlar inventario (desmarca para servicios)"
            checked={form.trackStock}
            onChange={(v) => model.set("trackStock", v)}
          />
          <Checkbox
            label="Activo"
            checked={form.active}
            onChange={(v) => model.set("active", v)}
          />
        </div>
        {form.id && (
          <p className="muted span-2">
            Para cambiar las existencias usa la sección «Inventario».
          </p>
        )}
        <FormActions className="span-2">
          <button type="button" className="btn" onClick={model.closeForm}>
            Cancelar
          </button>
          <button type="submit" className="btn primary">
            Guardar
          </button>
        </FormActions>
      </form>
    </Modal>
  );
}

function CategoriesModal({ model }: { model: ProductsModel }) {
  return (
    <Modal title="Categorías" onClose={model.closeCats}>
      <div className="row">
        <input
          className="input"
          placeholder="Nueva categoría"
          value={model.newCat}
          onChange={(e) => model.setNewCat(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && model.addCategory()}
        />
        <button className="btn primary" onClick={model.addCategory}>
          Agregar
        </button>
      </div>
      <ul className="list">
        {model.categories.map((c) => (
          <li key={c.id}>
            {c.name}
            <button
              className="btn small danger"
              onClick={() => model.removeCategory(c.id)}
            >
              Eliminar
            </button>
          </li>
        ))}
        {model.categories.length === 0 && <Empty text="Sin categorías" />}
      </ul>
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
              <p className="muted">
                Se ignoran estas columnas: {io.preview.ignoredColumns.join(", ")}.
              </p>
            )}
            {io.preview.errors.length > 0 && (
              <div className="banner">
                <strong>
                  {io.preview.errorsTotal} fila(s) con errores: no se importará nada hasta
                  corregirlas.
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
              <button
                className="btn primary"
                onClick={io.applyImport}
                disabled={io.busy || blocked !== null}
              >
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
  {
    key: "category",
    header: "Categoría",
    render: (p) => p.categoryName ?? "—",
  },
  {
    key: "price",
    header: "Precio",
    className: "num",
    headerClassName: "num",
    render: (p) => model.money(p.price),
  },
  {
    key: "cost",
    header: "Costo",
    className: "num muted",
    headerClassName: "num",
    render: (p) => model.money(p.cost),
  },
  {
    key: "stock",
    header: "Stock",
    className: "num",
    headerClassName: "num",
    cellClass: (p) =>
      p.trackStock && p.stock <= p.minStock ? "warn" : undefined,
    render: (p) => (p.trackStock ? fmtQty(p.stock) : "—"),
  },
  {
    key: "actions",
    header: "",
    className: "actions",
    render: (p) => (
      <>
        <button className="btn small" onClick={() => model.openEdit(p)}>
          Editar
        </button>
        {p.active && (
          <button className="btn small danger" onClick={() => model.remove(p)}>
            Desactivar
          </button>
        )}
      </>
    ),
  },
];

export default function Products() {
  const model = useProducts();

  return (
    <Page>
      <PageHeader
        title="Productos"
        actions={
          <div className="toolbar">
            <input
              className="input"
              placeholder="Buscar por nombre, SKU o código…"
              value={model.search}
              onChange={(e) => model.setSearch(e.target.value)}
            />
            <Checkbox
              label="Ver inactivos"
              checked={model.showInactive}
              onChange={model.setShowInactive}
            />
            <button className="btn" onClick={model.openCats}>
              Categorías
            </button>
            <button className="btn" onClick={model.catalog.openModal}>
              Importar / Exportar
            </button>
            <button className="btn primary" onClick={model.openNew}>
              + Nuevo producto
            </button>
          </div>
        }
      />

      <DataTable
        columns={columns(model)}
        rows={model.products}
        rowKey={(p) => p.id}
        rowClass={(p) => (p.active ? undefined : "inactive")}
        empty="Aún no hay productos."
      />

      <ProductForm model={model} />
      {model.catModal && <CategoriesModal model={model} />}
      {model.catalog.modal && <CatalogModal model={model} />}
    </Page>
  );
}
