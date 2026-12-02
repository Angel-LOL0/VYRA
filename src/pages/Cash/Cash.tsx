import { DataTable, Field, Page, PageHeader, Stat, Stats, Tabs } from "../../components";
import type { Column } from "../../components";
import { fmtDate } from "../../lib";
import type { CashSession } from "../../types";
import { useCash } from "./useCash";
import type { CashModel } from "./useCash";

function OpenForm({ model }: { model: CashModel }) {
  return (
    <form className="panel form-col narrow" onSubmit={model.openCash}>
      <h3>Abrir caja</h3>
      <Field label="Fondo inicial en efectivo">
        <input
          className="input"
          type="number"
          min="0"
          step="any"
          placeholder="0.00"
          value={model.opening}
          onChange={(e) => model.setOpening(e.target.value)}
        />
      </Field>
      <button className="btn primary" type="submit">
        Abrir caja
      </button>
    </form>
  );
}

function MovementForm({ model }: { model: CashModel }) {
  if (!model.summary) return null;
  return (
    <form className="panel form-col" onSubmit={model.addMovement}>
      <h3>Entrada / retiro de efectivo</h3>
      <Tabs<"in" | "out">
        items={[
          { key: "out", label: "Retiro / gasto" },
          { key: "in", label: "Entrada" },
        ]}
        value={model.mvKind}
        onChange={model.setMvKind}
      />
      <Field label="Monto">
        <input
          className="input"
          required
          type="number"
          min="0"
          step="any"
          value={model.mvAmount}
          onChange={(e) => model.setMvAmount(e.target.value)}
        />
      </Field>
      <Field label="Motivo">
        <input className="input" required value={model.mvReason} onChange={(e) => model.setMvReason(e.target.value)} />
      </Field>
      <button className="btn" type="submit">
        Registrar movimiento
      </button>
      <ul className="list">
        {model.summary.movements.map((m) => (
          <li key={m.id}>
            <span>
              {m.reason} <small className="muted">{fmtDate(m.createdAt)}</small>
            </span>
            <strong className={m.kind === "out" ? "neg" : "pos-n"}>
              {m.kind === "out" ? "−" : "+"}
              {model.money(m.amount)}
            </strong>
          </li>
        ))}
      </ul>
    </form>
  );
}

function CloseForm({ model }: { model: CashModel }) {
  if (!model.summary) return null;
  return (
    <form className="panel form-col" onSubmit={model.closeCash}>
      <h3>Corte y cierre de caja</h3>
      <Field label="Efectivo contado en caja">
        <input
          className="input"
          required
          type="number"
          min="0"
          step="any"
          value={model.counted}
          onChange={(e) => model.setCounted(e.target.value)}
        />
      </Field>
      {model.counted !== "" && (
        <p>
          Diferencia:{" "}
          <strong className={model.diff < 0 ? "neg" : "pos-n"}>
            {model.money(model.diff)} {model.diff < 0 ? "(faltante)" : model.diff > 0 ? "(sobrante)" : ""}
          </strong>
        </p>
      )}
      <Field label="Observaciones" hint="Obligatorias si el efectivo contado no coincide con el esperado">
        <input className="input" value={model.closeNote} onChange={(e) => model.setCloseNote(e.target.value)} />
      </Field>
      <button className="btn primary" type="submit">
        Cerrar caja
      </button>
    </form>
  );
}

const columns = (model: CashModel): Column<CashSession>[] => [
  { key: "id", header: "#", render: (s) => s.id },
  { key: "opened", header: "Apertura", className: "muted", render: (s) => fmtDate(s.openedAt) },
  { key: "closed", header: "Cierre", className: "muted", render: (s) => fmtDate(s.closedAt) },
  { key: "opening", header: "Fondo", className: "num", headerClassName: "num", render: (s) => model.money(s.openingAmount) },
  {
    key: "expected",
    header: "Esperado",
    className: "num",
    headerClassName: "num",
    render: (s) => (s.expectedAmount !== null ? model.money(s.expectedAmount) : "—"),
  },
  {
    key: "counted",
    header: "Contado",
    className: "num",
    headerClassName: "num",
    render: (s) => (s.closingAmount !== null ? model.money(s.closingAmount) : "—"),
  },
  {
    key: "difference",
    header: "Diferencia",
    className: "num",
    headerClassName: "num",
    cellClass: (s) => (s.difference !== null && s.difference < 0 ? "neg" : undefined),
    render: (s) => (s.difference !== null ? model.money(s.difference) : "—"),
  },
  { key: "by", header: "Abrió", className: "muted", render: (s) => s.openedByName ?? "—" },
  { key: "status", header: "Estado", render: (s) => (s.status === "open" ? "Abierta" : "Cerrada") },
];

export default function Cash() {
  const model = useCash();

  return (
    <Page>
      <PageHeader title="Caja" />

      {model.justClosed && (
        <div className="panel">
          <h3>Corte cerrado</h3>
          <p>
            Esperado: <strong>{model.money(model.justClosed.expected)}</strong> · Contado:{" "}
            <strong>{model.money(model.justClosed.session.closingAmount ?? 0)}</strong> · Diferencia:{" "}
            <strong
              className={
                (model.justClosed.session.closingAmount ?? 0) - model.justClosed.expected < 0 ? "neg" : "pos-n"
              }
            >
              {model.money((model.justClosed.session.closingAmount ?? 0) - model.justClosed.expected)}
            </strong>
          </p>
        </div>
      )}

      {!model.summary && <OpenForm model={model} />}

      {model.summary && (
        <>
          <Stats>
            <Stat label="Fondo inicial" value={model.money(model.summary.session.openingAmount)} />
            <Stat label="Ventas en efectivo" value={model.money(model.summary.cashSales)} />
            <Stat label="Tarjeta / Transferencia" value={model.money(model.summary.cardSales + model.summary.transferSales)} />
            <Stat label="Entradas / Retiros" value={`${model.money(model.summary.cashIn)} / ${model.money(model.summary.cashOut)}`} />
            <Stat tone="accent" label="Efectivo esperado en caja" value={model.money(model.summary.expected)} />
          </Stats>

          <div className="two-col">
            <MovementForm model={model} />
            <CloseForm model={model} />
          </div>
        </>
      )}

      <DataTable
        title="Historial de cortes"
        columns={columns(model)}
        rows={model.sessions}
        rowKey={(s) => s.id}
        empty="Aún no hay cortes de caja."
      />
    </Page>
  );
}
