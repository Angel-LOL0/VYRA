import { Field, Page, PageHeader } from "../../components";
import { useSettings } from "./useSettings";
import type { SettingsModel } from "./useSettings";

const CURRENCIES = ["MXN", "USD", "EUR", "COP", "ARS", "CLP", "PEN", "GTQ"];

export default function SettingsPage() {
  const model: SettingsModel = useSettings();
  const selected = (model.form.printer_name ?? "").trim();
  const missing =
    selected !== "" && !model.printers.some((p) => p.name === selected);

  return (
    <Page>
      <PageHeader title="Ajustes del negocio" />
      <form className="panel form-col narrow" onSubmit={model.submit}>
        <Field label="Nombre del negocio">
          <input className="input" value={model.form.business_name ?? ""} onChange={(e) => model.set("business_name", e.target.value)} />
        </Field>
        <Field label="Dirección">
          <input className="input" value={model.form.business_address ?? ""} onChange={(e) => model.set("business_address", e.target.value)} />
        </Field>
        <Field label="Teléfono">
          <input className="input" value={model.form.business_phone ?? ""} onChange={(e) => model.set("business_phone", e.target.value)} />
        </Field>
        <Field label="Moneda">
          <select className="input" value={model.form.currency ?? "MXN"} onChange={(e) => model.set("currency", e.target.value)}>
            {CURRENCIES.map((c) => (
              <option key={c}>{c}</option>
            ))}
          </select>
        </Field>
        <Field label="Impuesto por defecto en productos nuevos (%)">
          <input
            className="input"
            type="number"
            min="0"
            max="100"
            step="any"
            value={model.form.default_tax ?? "0"}
            onChange={(e) => model.set("default_tax", e.target.value)}
          />
        </Field>
        <Field label="Descuento máximo que puede dar un cajero (%)" hint="Los administradores no tienen límite">
          <input
            className="input"
            type="number"
            min="0"
            max="100"
            step="any"
            value={model.form.cashier_max_discount_pct ?? "10"}
            onChange={(e) => model.set("cashier_max_discount_pct", e.target.value)}
          />
        </Field>
        <Field label="Pie del ticket">
          <input className="input" value={model.form.ticket_footer ?? ""} onChange={(e) => model.set("ticket_footer", e.target.value)} />
        </Field>
        <Field
          label="Impresora térmica"
          hint="Se detectan las impresoras instaladas en Windows. Si la dejas en “Diálogo del sistema”, se abrirá la ventana de impresión al cobrar."
        >
          <div className="row-inline">
            <select
              className="input"
              value={selected}
              onChange={(e) => model.set("printer_name", e.target.value)}
              disabled={model.loadingPrinters}
            >
              <option value="">(Diálogo del sistema)</option>
              {missing && <option value={selected}>{selected} (no detectada)</option>}
              {model.printers.map((p) => (
                <option key={p.name} value={p.name}>
                  {p.name}
                  {p.isDefault ? " (predeterminada de Windows)" : ""}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="btn"
              onClick={() => void model.refreshPrinters(false)}
              disabled={model.loadingPrinters}
            >
              {model.loadingPrinters ? "Buscando..." : "Actualizar"}
            </button>
          </div>
          {missing && (
            <small className="text-warn">
              La impresora guardada no está detectada ahora. Revisa la conexión o elige otra.
            </small>
          )}
          {!model.loadingPrinters && model.printers.length === 0 && (
            <small className="muted">
              No se detectaron impresoras instaladas. Puedes escribir el nombre exacto de Windows.
            </small>
          )}
        </Field>

        {!model.loadingPrinters && model.printers.length === 0 && (
          <Field label="Nombre de impresora (manual)">
            <input
              className="input"
              value={model.form.printer_name ?? ""}
              placeholder="Ej. EPSON TM-T20III"
              onChange={(e) => model.set("printer_name", e.target.value)}
            />
          </Field>
        )}

        <button className="btn primary" type="submit">
          Guardar
        </button>
      </form>
    </Page>
  );
}
