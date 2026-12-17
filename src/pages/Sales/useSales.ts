import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { cents, centsToInput, errText, fmtQty, lineAmount, newToken, num } from "../../lib";
import type { CashSession, Category, Customer, PaymentMethod, Product, SaleDetail } from "../../types";

export type PriceMode = "normal" | "wholesale";

export interface CartLine {
  product: Product;
  quantity: number;
  unitPrice: number;
  priceMode: PriceMode;
}

export function useSales() {
  const { money, toast, settings } = useApp();
  const [products, setProducts] = useState<Product[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [cash, setCash] = useState<CashSession | null>(null);

  const [search, setSearch] = useState("");
  const [cat, setCat] = useState<number | null>(null);
  const [cart, setCart] = useState<CartLine[]>([]);
  const [customerId, setCustomerId] = useState("");
  const [discount, setDiscount] = useState("");
  const [method, setMethod] = useState<PaymentMethod>("cash");
  const [paid, setPaid] = useState("");
  const [priceMode, setPriceMode] = useState<PriceMode>("normal");
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<SaleDetail | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  // Identifica ESTE cobro. Si el cajero hace doble clic o reintenta tras un error de comunicación,
  // el mismo token hace que el núcleo devuelva la venta original en vez de crear otra.
  // Se renueva cada vez que cambia el contenido de la venta.
  const tokenRef = useRef(newToken());
  const touch = () => {
    tokenRef.current = newToken();
  };

  const load = async () => {
    try {
      const [p, c, cu, cs] = await Promise.all([
        api.listProducts(),
        api.listCategories(),
        api.listCustomers(),
        api.getCashSession(),
      ]);
      setProducts(p);
      setCategories(c);
      setCustomers(cu);
      setCash(cs);
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  useEffect(() => {
    load();
    searchRef.current?.focus();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return products.filter(
      (p) =>
        (cat === null || p.categoryId === cat) &&
        (!q ||
          p.name.toLowerCase().includes(q) ||
          (p.sku ?? "").toLowerCase().includes(q) ||
          (p.barcode ?? "").toLowerCase().includes(q)),
    );
  }, [products, search, cat]);

  const gross = cart.reduce((s, l) => s + lineAmount(l.unitPrice, l.quantity), 0);
  const discountNum = Math.min(Math.max(cents(discount), 0), gross);
  const total = Math.max(gross - discountNum, 0);
  const paidNum = paid === "" ? total : cents(paid);
  const change = Math.max(paidNum - total, 0);
  const canCharge = cash !== null && cart.length > 0 && !busy && (method !== "cash" || paidNum >= total);

    const effectivePrice = (p: Product, mode: PriceMode) =>
    mode === "wholesale" && p.wholesalePrice > 0 ? p.wholesalePrice : p.price;

  const addProduct = (p: Product) => {
    const inc = 1;
    const cur = cart.find((l) => l.product.id === p.id)?.quantity ?? 0;
    if (p.trackStock && cur + inc > p.stock) {
      toast(`Sin existencias suficientes de ?${p.name}?`, "err");
      return;
    }
    touch();
    setCart((prev) => {
      const i = prev.findIndex((l) => l.product.id === p.id);
      if (i >= 0) {
        return prev.map((l, idx) => {
          if (idx !== i) return l;
          const nextQty = Math.round((l.quantity + inc) * 1000) / 1000;
          return { ...l, quantity: nextQty, unitPrice: effectivePrice(l.product, l.priceMode), priceMode: l.priceMode };
        });
      }
      const mode = priceMode === "wholesale" && p.wholesalePrice > 0 ? "wholesale" : "normal";
      return [...prev, { product: p, quantity: inc, unitPrice: effectivePrice(p, mode), priceMode: mode }];
    });
  };

  const setQty = (id: number, q: number) => {
    const line = cart.find((l) => l.product.id === id);
    if (!line) return;
    if (!Number.isFinite(q) || q <= 0) return removeLine(id);
    let next = q;
    // For piece products keep 3 decimals max but don't force int (packs can be decimal rarely); kg/g allow decimals.
    next = Math.round(next * 1000) / 1000;
    if (line.product.trackStock && next > line.product.stock) {
      toast(`Solo hay ${fmtQty(line.product.stock)} en existencia`, "err");
      next = line.product.stock;
    }
    touch();
    setCart((prev) => prev.map((l) => (l.product.id === id ? { ...l, quantity: next } : l)));
  };

  const removeLine = (id: number) => {
    touch();
    setCart((prev) => prev.filter((l) => l.product.id !== id));
  };

  const onSearchKey = async (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key !== "Enter") return;
    const code = search.trim();
    if (!code) return;
    try {
      const p = await api.getProductByCode(code);
      if (p) {
        addProduct(p);
        setSearch("");
      } else if (filtered.length === 1) {
        addProduct(filtered[0]);
        setSearch("");
      } else {
        toast("No se encontró un producto con ese código", "err");
      }
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const changeCustomer = (id: string) => {
    touch();
    setCustomerId(id);
  };

  const changeDiscount = (value: string) => {
    touch();
    setDiscount(value);
  };

  const changePriceMode = (mode: PriceMode) => {
    touch();
    setPriceMode(mode);
    setCart((prev) => prev.map((l) => {
      const canWholesale = l.product.wholesalePrice > 0;
      const nextMode = mode === "wholesale" && canWholesale ? "wholesale" : "normal";
      return { ...l, priceMode: nextMode, unitPrice: effectivePrice(l.product, nextMode) };
    }));
  };

  const setLineMode = (id: number, mode: PriceMode) => {
    touch();
    setCart((prev) => prev.map((l) => {
      if (l.product.id !== id) return l;
      const canWholesale = l.product.wholesalePrice > 0;
      const nextMode = mode === "wholesale" && canWholesale ? "wholesale" : "normal";
      return { ...l, priceMode: nextMode, unitPrice: effectivePrice(l.product, nextMode) };
    }));
  };

  const resetSale = () => {
    touch();
    setCart([]);
    setDiscount("");
    setPaid("");
    setCustomerId("");
    setMethod("cash");
    // keep selected mode for next sale
  };

  const charge = async () => {
    setBusy(true);
    try {
      const detail = await api.createSale({
        clientToken: tokenRef.current,
        customerId: customerId ? Number(customerId) : null,
        items: cart.map((l) => ({
          productId: l.product.id,
          quantity: l.quantity,
          unitPrice: l.unitPrice,
          discount: 0,
        })),
        discount: discountNum,
        paymentMethod: method,
        amountPaid: paidNum,
        note: null,
      });
      if (detail.replayed)
        toast("Este cobro ya estaba registrado: se muestra la venta original (no se duplicó)");
      setDone(detail);
      resetSale();
      await load();
    } catch (e) {
      toast(errText(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const closeDone = () => {
    setDone(null);
    searchRef.current?.focus();
  };

  return {
    money,
    toast,
    settings,
    products,
    categories,
    customers,
    cash,
    search,
    setSearch,
    cat,
    setCat,
    cart,
    customerId,
    setCustomerId,
    discount,
    setDiscount,
    method,
    setMethod,
    paid,
    setPaid,
    priceMode,
    setPriceMode,
    busy,
    done,
    searchRef,
    filtered,
    total,
    change,
    canCharge,
    changeCustomer,
    changeDiscount,
    changePriceMode,
    setLineMode,
    addProduct,
    setQty,
    removeLine,
    onSearchKey,
    resetSale,
    charge,
    closeDone,
  };
}

export type SalesModel = ReturnType<typeof useSales>;
