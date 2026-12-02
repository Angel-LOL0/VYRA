import { DataTable } from "../../components";
import type { Column } from "../../components";
import { fmtDate } from "../../lib";
import type { AuditEntry } from "../../types";
import { useAudit } from "./useAudit";
import type { AuditModel } from "./useAudit";

const LEVEL_LABEL: Record<string, string> = { info: "Info", ok: "Correcto", warn: "Atención", alert: "Alerta" };

const columns = (model: AuditModel): Column<AuditEntry>[] => [
  { key: "date", header: "Fecha", className: "muted", render: (r) => fmtDate(r.createdAt) },
  { key: "user", header: "Usuario", render: (r) => r.username ?? "—" },
  {
    key: "what",
    header: "Qué pasó",
    render: (r) => (
      <>
        <strong>{r.title}</strong>
        <div>
          <span className={`pill lvl-${r.level}`}>{LEVEL_LABEL[r.level] ?? r.level}</span>{" "}
          <span className="muted">{r.category}</span>
        </div>
      </>
    ),
  },
  {
    key: "detail",
    header: "Detalle",
    render: (r) => (
      <>
        {r.summary}
        {model.showRaw && (
          <div className="muted">
            {r.action}: {r.detail}
          </div>
        )}
      </>
    ),
  },
];

export default function Audit() {
  const model = useAudit();

  return (
    <div className="panel">
      <div className="toolbar" style={{ display: "flex", gap: 8, flexWrap: "wrap", marginBottom: 8 }}>
        <input className="input" placeholder="Buscar…" value={model.q} onChange={(e) => model.setQ(e.target.value)} />
        <select className="input" value={model.category} onChange={(e) => model.setCategory(e.target.value)}>
          <option value="">Todas las áreas</option>
          {model.categories.map((c) => (
            <option key={c}>{c}</option>
          ))}
        </select>
        <label className="muted">
          <input type="checkbox" checked={model.onlyImportant} onChange={(e) => model.setOnlyImportant(e.target.checked)} /> Solo lo importante
        </label>
        <label className="muted">
          <input type="checkbox" checked={model.showRaw} onChange={(e) => model.setShowRaw(e.target.checked)} /> Datos técnicos
        </label>
      </div>
      <DataTable columns={columns(model)} rows={model.shown} rowKey={(r) => r.id} panel={false} empty="Sin eventos" />
    </div>
  );
}
