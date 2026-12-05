import { useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText, today } from "../../lib";
import type { Sale, SaleDetail } from "../../types";

export function useHistory() {
  const { money, toast, isAdmin, settings } = useApp();
  const [from, setFrom] = useState(today());
  const [to, setTo] = useState(today());
  const [sales, setSales] = useState<Sale[]>([]);
  const [detail, setDetail] = useState<SaleDetail | null>(null);

  const load = async () => {
    try {
      setSales(await api.listSales(from, to));
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [from, to]);

  const view = async (id: number) => {
    try {
      setDetail(await api.getSale(id));
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  const cancel = async () => {
    if (!detail) return;
    if (!confirm(`¿Cancelar la venta ${detail.folio}? Se devolverán las existencias al inventario.`)) return;
    const reason = window.prompt("Motivo de la cancelación (opcional):") ?? "";
    try {
      await api.cancelSale(detail.id, reason.trim() || null);
      toast("Venta cancelada");
      setDetail(await api.getSale(detail.id));
      load();
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  const completed = sales.filter((s) => s.status === "completed");
  const total = completed.reduce((s, x) => s + x.total, 0);

  return {
    money,
    toast,
    isAdmin,
    settings,
    from,
    setFrom,
    to,
    setTo,
    sales,
    detail,
    setDetail,
    completed,
    total,
    view,
    cancel,
  };
}

export type HistoryModel = ReturnType<typeof useHistory>;
