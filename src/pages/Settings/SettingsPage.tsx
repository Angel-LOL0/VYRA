import { Field, Page, PageHeader } from "../../components";
import { useSettings } from "./useSettings";
import type { SettingsModel } from "./useSettings";

const CURRENCIES = ["MXN", "USD", "EUR", "COP", "ARS", "CLP", "PEN", "GTQ"];

export default function SettingsPage() {
  const model: SettingsModel = useSettings();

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
          label="Impresora térmica (nombre de Windows)"
          hint="Si la dejas vacía, se abre el diálogo de impresión del sistema. Debe coincidir con el nombre exacto del dispositivo en Windows."
        >
          <input
            className="input"
            value={model.form.printer_name ?? ""}
            placeholder="Ej. EPSON TM-T20III"
            onChange={(e) => model.set("printer_name", e.target.value)}
          />
        </Field>
        <button className="btn primary" type="submit">
          Guardar
        </button>
      </form>
    </Page>
  );
}
