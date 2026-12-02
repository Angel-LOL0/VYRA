import { FormEvent, useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { cents, errText } from "../../lib";
import type { CashSession, CashSummary } from "../../types";

export function useCash() {
  const { money, toast } = useApp();
  const [summary, setSummary] = useState<CashSummary | null>(null);
  const [sessions, setSessions] = useState<CashSession[]>([]);
  const [opening, setOpening] = useState("");
  const [mvKind, setMvKind] = useState<"in" | "out">("out");
  const [mvAmount, setMvAmount] = useState("");
  const [mvReason, setMvReason] = useState("");
  const [counted, setCounted] = useState("");
  const [closeNote, setCloseNote] = useState("");
  const [justClosed, setJustClosed] = useState<CashSummary | null>(null);

  const load = async () => {
    try {
      const open = await api.getCashSession();
      setSummary(open ? await api.cashSummary(open.id) : null);
      setSessions(await api.listCashSessions(30));
    } catch (e) {
      toast(errText(e), "err");
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const openCash = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await api.openCash(cents(opening));
      setOpening("");
      setJustClosed(null);
      toast("Caja abierta");
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const addMovement = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await api.addCashMovement(mvKind, cents(mvAmount), mvReason);
      setMvAmount("");
      setMvReason("");
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const closeCash = async (e: FormEvent) => {
    e.preventDefault();
    if (!confirm("¿Cerrar la caja y generar el corte?")) return;
    try {
      const result = await api.closeCash(cents(counted), closeNote || null);
      setJustClosed(result);
      setCounted("");
      setCloseNote("");
      load();
    } catch (err) {
      toast(errText(err), "err");
    }
  };

  const diff = summary ? cents(counted) - summary.expected : 0;

  return {
    money,
    summary,
    sessions,
    opening,
    setOpening,
    mvKind,
    setMvKind,
    mvAmount,
    setMvAmount,
    mvReason,
    setMvReason,
    counted,
    setCounted,
    closeNote,
    setCloseNote,
    justClosed,
    diff,
    openCash,
    addMovement,
    closeCash,
  };
}

export type CashModel = ReturnType<typeof useCash>;
