import { Banner, FormActions, Modal, Tabs, Ticket } from "../../components";
import { centsToInput, fmtQty, isDecimalUnit, lineAmount, num, PAYMENT_LABEL, printSale, unitLabel } from "../../lib";
import type { PageKey, PaymentMethod, Product } from "../../types";
import { useSales } from "./useSales";
import type { CartLine } from "./useSales";

type Money = (cents: number) => string;

function ProductCard({ product, money, onAdd }: { product: Product; money: Money; onAdd: (p: Product) => void }) {
  const out = product.trackStock && product.stock <= 0;
  const hasWholesale = product.wholesalePrice > 0;
  return (
    <button className={`product-card ${out ? "out" : ""}`} onClick={() => onAdd(product)} disabled={out}>
      <span className="pc-name">{product.name}</span>
      <span className="pc-price">{money(product.price)} <small className="muted">/ {unitLabel(product.saleUnit)}</small></span>
      {hasWholesale && <span className="pc-stock">Mayoreo: {money(product.wholesalePrice)} / {unitLabel(product.saleUnit)}</span>}
      <span className="pc-stock">
        {product.trackStock ? (out ? "Agotado" : `Stock: ${fmtQty(product.stock)} ${unitLabel(product.saleUnit)}`) : "Servicio"}
      </span>
    </button>
  );
}

function CartItem({
  line,
  money,
  onQty,
  onRemove,
  onMode,
}: {
  line: CartLine;
  money: Money;
  onQty: (id: number, q: number) => void;
  onRemove: (id: number) => void;
  onMode: (id: number, mode: "normal" | "wholesale") => void;
}) {
  return (
    <div className="cart-line">
      <div className="cl-top">
        <span className="cl-name">{line.product.name}</span>
        <button className="btn ghost icon" onClick={() => onRemove(line.product.id)} aria-label="Quitar">
          ✕
        </button>
      </div>
            <div className="cl-bottom">
        <div className="qty">
          <button className="btn small" onClick={() => onQty(line.product.id, line.quantity - (isDecimalUnit(line.product.saleUnit) ? 0.1 : 1))}>
            -
          </button>
          <input
            className="input qty-input"
            type="number"
            min="0"
            step={isDecimalUnit(line.product.saleUnit) ? "0.001" : "1"}
            value={line.quantity}
            onChange={(e) => onQty(line.product.id, num(e.target.value))}
          />
          <button className="btn small" onClick={() => onQty(line.product.id, line.quantity + (isDecimalUnit(line.product.saleUnit) ? 0.1 : 1))}>
            +
          </button>
          <span className="muted">{unitLabel(line.product.saleUnit)}</span>
        </div>
        <span className="muted">{money(line.unitPrice)} / {unitLabel(line.product.saleUnit)}</span>
        <strong>{money(lineAmount(line.unitPrice, line.quantity))}</strong>
      </div>
      {line.product.wholesalePrice > 0 && (
        <div className="row-inline cart-price-mode">
          <small className="muted">Precio:</small>
          <button className={`btn small ${line.priceMode === "normal" ? "primary" : ""}`} onClick={() => onMode(line.product.id, "normal")}>Menudeo</button>
          <button className={`btn small ${line.priceMode === "wholesale" ? "primary" : ""}`} onClick={() => onMode(line.product.id, "wholesale")}>Mayoreo</button>
        </div>
      )}
    </div>
  );
}

export default function Sales({ goTo }: { goTo: (page: PageKey) => void }) {
  const s = useSales();

  return (
    <div className="pos">
      <section className="pos-left">
        {!s.cash && (
          <Banner>
            No hay caja abierta: abre la caja para poder cobrar.
            <button className="btn small" onClick={() => goTo("cash")}>
              Abrir caja
            </button>
          </Banner>
        )}
        <input
          ref={s.searchRef}
          className="input big"
          placeholder="Escanea un código o busca por nombre / SKU…  (Enter para agregar)"
          value={s.search}
          onChange={(e) => s.setSearch(e.target.value)}
          onKeyDown={s.onSearchKey}
        />
        <Tabs
          variant="chips"
          items={[{ key: 0, label: "Todos" }, ...s.categories.map((c) => ({ key: c.id, label: c.name }))]}
          value={s.cat ?? 0}
          onChange={(k) => s.setCat(k === 0 ? null : k)}
        />
        <div className="product-grid">
          {s.filtered.map((p) => (
            <ProductCard key={p.id} product={p} money={s.money} onAdd={s.addProduct} />
          ))}
          {s.filtered.length === 0 && (
            <div className="empty">No hay productos. Agrégalos en la sección «Productos».</div>
          )}
        </div>
      </section>

      <section className="cart panel">
        <div className="cart-header">
          <h3>Venta actual</h3>
          <div className="row-inline">
            <span className="muted">Modo</span>
            <button className={`btn small ${s.priceMode === "normal" ? "primary" : ""}`} onClick={() => s.changePriceMode("normal")}>Menudeo</button>
            <button className={`btn small ${s.priceMode === "wholesale" ? "primary" : ""}`} onClick={() => s.changePriceMode("wholesale")}>Mayoreo</button>
          </div>
        </div>
        <div className="cart-lines">
          {s.cart.length === 0 && <div className="empty">El carrito está vacío</div>}
          {s.cart.map((l) => (
            <CartItem key={l.product.id} line={l} money={s.money} onQty={s.setQty} onRemove={s.removeLine} onMode={s.setLineMode} />
          ))}
        </div>

        <div className="cart-footer">
          <select className="input" value={s.customerId} onChange={(e) => s.changeCustomer(e.target.value)}>
            <option value="">Cliente: público en general</option>
            {s.customers.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>

          <div className="row">
            <span>Descuento</span>
            <input
              className="input short"
              type="number"
              min="0"
              step="any"
              placeholder="0.00"
              value={s.discount}
              onChange={(e) => s.changeDiscount(e.target.value)}
            />
          </div>

          <div className="row total-row">
            <span>Total</span>
            <strong>{s.money(s.total)}</strong>
          </div>

          <Tabs<PaymentMethod>
            variant="pay-methods"
            items={(Object.keys(PAYMENT_LABEL) as PaymentMethod[]).map((m) => ({ key: m, label: PAYMENT_LABEL[m] }))}
            value={s.method}
            onChange={s.setMethod}
          />

          {s.method === "cash" && (
            <>
              <div className="row">
                <span>Recibido</span>
                <input
                  className="input short"
                  type="number"
                  min="0"
                  step="any"
                  placeholder={centsToInput(s.total)}
                  value={s.paid}
                  onChange={(e) => s.setPaid(e.target.value)}
                />
              </div>
              <div className="quick-cash">
                <button className="btn small" onClick={() => s.setPaid(centsToInput(s.total))}>
                  Exacto
                </button>
                {[50, 100, 200, 500].map((v) => (
                  <button key={v} className="btn small" onClick={() => s.setPaid(String(v))}>
                    {v}
                  </button>
                ))}
              </div>
              <div className="row">
                <span>Cambio</span>
                <strong>{s.money(s.change)}</strong>
              </div>
            </>
          )}

          <button className="btn primary big" disabled={!s.canCharge} onClick={s.charge}>
            {s.busy ? "Procesando…" : `Cobrar ${s.money(s.total)}`}
          </button>
          {s.cart.length > 0 && (
            <button className="btn ghost" onClick={s.resetSale}>
              Vaciar venta
            </button>
          )}
        </div>
      </section>

      {s.done && (
        <Modal title={`Venta ${s.done.folio} registrada`} onClose={s.closeDone}>
          <Ticket sale={s.done} />
          <FormActions className="no-print">
            <button className="btn" onClick={() => printSale(s.done!.id, s.settings.printer_name, s.toast)}>
              Imprimir ticket
            </button>
            <button className="btn primary" onClick={s.closeDone}>
              Nueva venta
            </button>
          </FormActions>
        </Modal>
      )}
    </div>
  );
}
