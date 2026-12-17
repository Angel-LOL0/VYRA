import { Checkbox, DataTable, Field, FormActions, Modal, Page, PageHeader, Stat, Stats, Tabs } from "../../components";
import type { Column } from "../../components";
import { fmtDate, fmtQty, isDecimalUnit, lineAmount, MOVEMENT_LABEL, unitLabel } from "../../lib";
import type { Product, StockMovement } from "../../types";
import { useInventory } from "./useInventory";
import type { InventoryModel } from "./useInventory";

const stockColumns = (model: InventoryModel): Column<Product>[] => [
  { key: "name", header: "Producto", render: (p) => p.name },
  {
    key: "stock",
    header: "Existencia",
    className: "num",
    headerClassName: "num",
    cellClass: (p) => (p.stock <= p.minStock ? "warn" : undefined),
    render: (p) => `${fmtQty(p.stock)} ${unitLabel(p.saleUnit)}`,
  },
  { key: "min", header: "Mínimo", className: "num muted", headerClassName: "num", render: (p) => `${fmtQty(p.minStock)} ${unitLabel(p.saleUnit)}` },
  {
    key: "value",
    header: "Valor",
    className: "num",
    headerClassName: "num",
    render: (p) => model.money(lineAmount(p.cost, Math.max(p.stock, 0))),
  },
  {
    key: "actions",
    header: "",
    className: "actions",
    render: (p) => (
      <button className="btn small" onClick={() => model.open(p)}>
        Ajustar
      </button>
    ),
  },
];

const moveColumns: Column<StockMovement>[] = [
  { key: "date", header: "Fecha", className: "muted", render: (m) => fmtDate(m.createdAt) },
  { key: "product", header: "Producto", render: (m) => m.productName },
  { key: "kind", header: "Tipo", render: (m) => MOVEMENT_LABEL[m.kind] ?? m.kind },
  {
    key: "qty",
    header: "Cantidad",
    className: "num",
    headerClassName: "num",
    cellClass: (m) => (m.quantity < 0 ? "neg" : "pos-n"),
    render: (m) => `${m.quantity > 0 ? "+" : ""}${fmtQty(m.quantity)}`,
  },
  { key: "user", header: "Usuario", className: "muted", render: (m) => m.userName ?? "—" },
  { key: "note", header: "Nota", className: "muted", render: (m) => m.note ?? "" },
];

function AdjustModal({ model }: { model: InventoryModel }) {
  if (!model.target) return null;
  return (
    <Modal title={`Ajustar: ${model.target.name}`} onClose={model.close}>
      <form onSubmit={model.submit} className="form-col">
        <p className="muted">Existencia actual: {fmtQty(model.target.stock)} {unitLabel(model.target.saleUnit)}</p>
        <Field label="Tipo de movimiento">
          <select className="input" value={model.kind} onChange={(e) => model.setKind(e.target.value)}>
            <option value="purchase">Entrada de mercancía (suma)</option>
            <option value="waste">Merma / salida (resta)</option>
            <option value="adjustment">Ajuste de conteo (+/− con signo)</option>
          </select>
        </Field>
        <Field label={`Cantidad (${unitLabel(model.target.saleUnit)})`} hint={model.kind === "adjustment" ? "Usa un n?mero negativo para restar." : undefined}>
          <input
            className="input"
            required
            autoFocus
            type="number"
            step={isDecimalUnit(model.target.saleUnit) ? "0.001" : "1"}
            min={model.kind === "adjustment" ? undefined : "0"}
            value={model.qty}
            onChange={(e) => model.setQty(e.target.value)}
          />
        </Field>
        <Field label="Nota">
          <input
            className="input"
            value={model.note}
            onChange={(e) => model.setNote(e.target.value)}
            placeholder="Proveedor, motivo, folio…"
          />
        </Field>
        <FormActions>
          <button type="button" className="btn" onClick={model.close}>
            Cancelar
          </button>
          <button type="submit" className="btn primary">
            Aplicar
          </button>
        </FormActions>
      </form>
    </Modal>
  );
}

export default function Inventory() {
  const model = useInventory();

  return (
    <Page>
      <PageHeader
        title="Inventario"
        actions={
          <div className="toolbar">
            <Tabs
              items={[
                { key: "stock", label: "Existencias" },
                { key: "moves", label: "Movimientos" },
              ]}
              value={model.tab}
              onChange={model.setTab}
            />
            {model.tab === "stock" && (
              <>
                <input className="input" placeholder="Buscar…" value={model.search} onChange={(e) => model.setSearch(e.target.value)} />
                <Checkbox label="Solo bajo mínimo" checked={model.onlyLow} onChange={model.setOnlyLow} />
              </>
            )}
          </div>
        }
      />

      {model.tab === "stock" && (
        <>
          <Stats>
            <Stat label="Productos con control" value={model.products.length} />
            <Stat
              label="Bajo mínimo"
              value={model.products.filter((p) => p.stock <= p.minStock).length}
              valueClass={model.products.some((p) => p.stock <= p.minStock) ? "warn" : undefined}
            />
            <Stat label="Valor del inventario (costo)" value={model.money(model.value)} />
          </Stats>
          <DataTable columns={stockColumns(model)} rows={model.shown} rowKey={(p) => p.id} empty="Sin productos para mostrar." />
        </>
      )}

      {model.tab === "moves" && <DataTable columns={moveColumns} rows={model.moves} rowKey={(m) => m.id} empty="Todavía no hay movimientos." />}

      <AdjustModal model={model} />
    </Page>
  );
}
