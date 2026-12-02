import { DataTable, Page, PageHeader, Stat, Stats, Tabs } from "../../components";
import type { Column } from "../../components";
import { fmtQty, PAYMENT_LABEL } from "../../lib";
import type { PaymentMethod, Report } from "../../types";
import { PERIODS, useReports } from "./useReports";
import type { ReportsModel } from "./useReports";

type TopProduct = Report["topProducts"][number];
type ByPayment = Report["byPayment"][number];

const topColumns = (model: ReportsModel): Column<TopProduct>[] => [
  { key: "name", header: "Producto", render: (p) => p.name },
  { key: "qty", header: "Cant.", className: "num", headerClassName: "num", render: (p) => fmtQty(p.quantity) },
  { key: "total", header: "Total", className: "num", headerClassName: "num", render: (p) => model.money(p.total) },
];

const paymentColumns = (model: ReportsModel): Column<ByPayment>[] => [
  { key: "method", header: "Método", render: (p) => PAYMENT_LABEL[p.method as PaymentMethod] },
  { key: "count", header: "Tickets", className: "num", headerClassName: "num", render: (p) => p.count },
  { key: "total", header: "Total", className: "num", headerClassName: "num", render: (p) => model.money(p.total) },
];

export default function Reports() {
  const model = useReports();

  return (
    <Page>
      <PageHeader title="Reportes" />

      {model.dash && (
        <Stats>
          <Stat tone="accent" label="Ventas de hoy" value={model.money(model.dash.todayTotal)} hint={`${model.dash.todayCount} tickets`} />
          <Stat label="Ventas del mes" value={model.money(model.dash.monthTotal)} />
          <Stat
            label="Productos bajo mínimo"
            value={model.dash.lowStockCount}
            valueClass={model.dash.lowStockCount > 0 ? "warn" : undefined}
          />
          <Stat label="Valor del inventario" value={model.money(model.dash.inventoryValue)} />
        </Stats>
      )}

      <div className="toolbar">
        <Tabs items={PERIODS.map((p) => ({ key: p.days, label: p.label }))} value={model.days} onChange={model.setDays} />
      </div>

      {model.report && (
        <>
          <Stats>
            <Stat label="Ventas del periodo" value={model.money(model.report.totals.total)} hint={`${model.report.totals.count} tickets`} />
            <Stat label="Ticket promedio" value={model.money(model.ticket)} />
            <Stat label="Impuestos incluidos" value={model.money(model.report.totals.tax)} />
            <Stat label="Descuentos" value={model.money(model.report.totals.discount)} />
            <Stat label="Utilidad estimada" value={model.money(model.report.totals.profit)} />
          </Stats>

          <div className="panel">
            <h3>Ventas por día</h3>
            <div className="bars">
              {model.report.byDay.map((d) => (
                <div key={d.day} className="bar-col" title={`${d.day}: ${model.money(d.total)} (${d.count} tickets)`}>
                  <div className="bar" style={{ height: `${(d.total / model.max) * 100}%` }} />
                  <small>{model.days <= 7 ? d.day.slice(5) : d.day.slice(8)}</small>
                </div>
              ))}
            </div>
          </div>

          <div className="two-col">
            <DataTable
              title="Productos más vendidos"
              columns={topColumns(model)}
              rows={model.report.topProducts}
              rowKey={(_, i) => i}
              empty="Sin ventas en el periodo."
            />
            <DataTable
              title="Por método de pago"
              columns={paymentColumns(model)}
              rows={model.report.byPayment}
              rowKey={(p) => p.method}
              empty="Sin ventas en el periodo."
            />
          </div>
        </>
      )}
    </Page>
  );
}
