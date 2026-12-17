import type { SaleDetail } from "../types";
import { useApp } from "../context";
import { fmtDate, fmtQty, PAYMENT_LABEL, unitLabel } from "../lib";

/** Ticket de venta (se imprime con window.print; el CSS oculta todo lo demás). */
export function Ticket({ sale }: { sale: SaleDetail }) {
  const { settings, money } = useApp();
  return (
    <div className="ticket print-area">
      <div className="ticket-center">
        <strong>{settings.business_name || "Mi Negocio"}</strong>
        {settings.business_address && <div>{settings.business_address}</div>}
        {settings.business_phone && <div>Tel. {settings.business_phone}</div>}
      </div>
      <hr />
      <div>Folio: {sale.folio}</div>
      <div>Fecha: {fmtDate(sale.createdAt)}</div>
      {sale.cashier && <div>Atendió: {sale.cashier}</div>}
      {sale.customerName && <div>Cliente: {sale.customerName}</div>}
      {sale.status === "cancelled" && <div className="ticket-cancel">*** CANCELADA ***</div>}
      <hr />
      {sale.items.map((it, i) => (
        <div key={i} className="ticket-item">
          <div>{it.name}</div>
          <div className="ticket-row">
            <span>
              {fmtQty(it.quantity)} x {money(it.unitPrice)}
            </span>
            <span>{money(it.total)}</span>
          </div>
        </div>
      ))}
      <hr />
      <div className="ticket-row">
        <span>Subtotal</span>
        <span>{money(sale.subtotal)}</span>
      </div>
      {sale.discount > 0 && (
        <div className="ticket-row">
          <span>Descuento</span>
          <span>-{money(sale.discount)}</span>
        </div>
      )}
      <div className="ticket-row">
        <span>Impuestos</span>
        <span>{money(sale.tax)}</span>
      </div>
      <div className="ticket-row total">
        <span>TOTAL</span>
        <span>{money(sale.total)}</span>
      </div>
      <div className="ticket-row">
        <span>{PAYMENT_LABEL[sale.paymentMethod]}</span>
        <span>{money(sale.amountPaid)}</span>
      </div>
      {sale.changeAmount > 0 && (
        <div className="ticket-row">
          <span>Cambio</span>
          <span>{money(sale.changeAmount)}</span>
        </div>
      )}
      <hr />
      <div className="ticket-center">{settings.ticket_footer}</div>
    </div>
  );
}
