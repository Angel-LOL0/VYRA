import { Banner, DataTable } from "../../components";
import type { Column } from "../../components";
import type { Issue } from "../../types";
import { useVerify } from "./useVerify";

const columns: Column<Issue>[] = [
  { key: "kind", header: "Tipo", render: (i) => i.kind },
  { key: "reference", header: "Referencia", render: (i) => i.reference },
  { key: "detail", header: "Detalle", className: "muted", render: (i) => i.detail },
];

export default function Verify() {
  const model = useVerify();

  return (
    <div className="panel form-col">
      <h3>Comprobar que todos los movimientos coinciden</h3>
      <p className="muted">
        Recalcula desde cero y compara: existencias contra movimientos de inventario, cada venta contra sus partidas,
        impuestos y pago, y cada caja cerrada contra su arqueo. No modifica nada.
      </p>
      <div>
        <button className="btn primary" onClick={model.run} disabled={model.busy}>
          {model.busy ? "Comprobando…" : "Ejecutar comprobación"}
        </button>
      </div>
      {model.report && (
        <>
          <Banner ok={model.report.ok}>
            {model.report.ok
              ? `Todo coincide ✓  (${model.report.checkedProducts} productos, ${model.report.checkedSales} ventas, ${model.report.checkedSessions} cajas cerradas)`
              : `Se encontraron ${model.report.issues.length} discrepancia(s)`}
          </Banner>
          {!model.report.ok && (
            <DataTable columns={columns} rows={model.report.issues} rowKey={(_, i) => i} panel={false} empty="Sin discrepancias" />
          )}
        </>
      )}
    </div>
  );
}
