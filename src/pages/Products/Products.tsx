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
    </Page>
  );
}
