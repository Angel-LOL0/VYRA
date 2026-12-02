import { FormEvent, useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText, lineAmount, num } from "../../lib";
import type { Product, StockMovement } from "../../types";

export type InventoryTab = "stock" | "moves";

export function useInventory() {
  const { money, toast } = useApp();
  const [tab, setTab] = useState<InventoryTab>("stock");
  const [products, setProducts] = useState<Product[]>([]);
  const [moves, setMoves] = useState<StockMovement[]>([]);
  const [search, setSearch] = useState("");
  const [onlyLow, setOnlyLow] = useState(false);
  const [target, setTarget] = useState<Product | null>(null);
  const [kind, setKind] = useState("purchase");
  const [qty, setQty] = useState("");
  const [note, setNote] = useState("");

  const load = async () => {
    try {
      const [p, m] = await Promise.all([api.listProducts(search), api.listStockMovements(undefined, 300)]);
      setProducts(p.filter((x) => x.trackStock));
      setMoves(m);
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search]);

  const shown = onlyLow ? products.filter((p) => p.stock <= p.minStock) : products;
  const value = products.reduce((s, p) => s + lineAmount(p.cost, Math.max(p.stock, 0)), 0);

  const open = (p: Product) => {
    setTarget(p);
    setKind("purchase");
    setQty("");
    setNote("");
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!target) return;
    try {
      await api.adjustStock(target.id, num(qty), kind, note || null);
      toast("Inventario actualizado");
      setTarget(null);
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  return {
    money,
    tab,
    setTab,
    products,
    shown,
    moves,
    search,
    setSearch,
    onlyLow,
    setOnlyLow,
    target,
    open,
    close: () => setTarget(null),
    kind,
    setKind,
    qty,
    setQty,
    note,
    setNote,
    value,
    submit,
  };
}

export type InventoryModel = ReturnType<typeof useInventory>;
