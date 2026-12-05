import { DataTable, FormActions, Modal, Page, PageHeader, Stat, Stats, Ticket } from "../../components";
import type { Column } from "../../components";
import { fmtDate, PAYMENT_LABEL, printSale } from "../../lib";
import type { Sale } from "../../types";
import { useHistory } from "./useHistory";
import type { HistoryModel } from "./useHistory";

const columns = (model: HistoryModel): Column<Sale>[] => [
  { key: "folio", header: "Folio", render: (s) => s.folio },
  { key: "date", header: "Fecha", className: "muted", render: (s) => fmtDate(s.createdAt) },
  { key: "customer", header: "Cliente", render: (s) => s.customerName ?? "Público en general" },
  { key: "cashier", header: "Cajero", className: "muted", render: (s) => s.cashier ?? "—" },
  { key: "payment", header: "Pago", render: (s) => PAYMENT_LABEL[s.paymentMethod] },
  { key: "total", header: "Total", className: "num", headerClassName: "num", render: (s) => model.money(s.total) },
  { key: "status", header: "Estado", render: (s) => (s.status === "cancelled" ? "Cancelada" : "Completada") },
  {
    key: "actions",
    header: "",
    className: "actions",
    render: (s) => (
      <button className="btn small" onClick={() => model.view(s.id)}>
        Ver
      </button>
    ),
  },
];

export default function History() {
  const model = useHistory();

  return (
    <Page>
      <PageHeader
        title="Historial de ventas"
        actions={
          <div className="toolbar">
            <label className="check">
              Desde
              <input className="input" type="date" value={model.from} onChange={(e) => model.setFrom(e.target.value)} />
            </label>
            <label className="check">
              Hasta
              <input className="input" type="date" value={model.to} onChange={(e) => model.setTo(e.target.value)} />
            </label>
          </div>
        }
      />

      <Stats>
        <Stat label="Ventas (no canceladas)" value={model.completed.length} />
        <Stat tone="accent" label="Total vendido" value={model.money(model.total)} />
      </Stats>

      <DataTable
        columns={columns(model)}
        rows={model.sales}
        rowKey={(s) => s.id}
        rowClass={(s) => (s.status === "cancelled" ? "inactive" : undefined)}
        empty="No hay ventas en este periodo."
      />

      {model.detail && (
        <Modal title={`Venta ${model.detail.folio}`} onClose={() => model.setDetail(null)}>
          <Ticket sale={model.detail} />
          <FormActions className="no-print">
            {model.isAdmin && model.detail.status === "completed" && (
              <button className="btn danger" onClick={model.cancel}>
                Cancelar venta
              </button>
            )}
            <button className="btn" onClick={() => printSale(model.detail!.id, model.settings.printer_name, model.toast)}>
              Imprimir
            </button>
            <button className="btn primary" onClick={() => model.setDetail(null)}>
              Cerrar
            </button>
          </FormActions>
        </Modal>
      )}
    </Page>
  );
}
