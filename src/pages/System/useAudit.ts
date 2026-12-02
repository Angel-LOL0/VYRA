import { useEffect, useState } from "react";
import { api } from "../../api";
import { useApp } from "../../context";
import { errText } from "../../lib";
import type { AuditEntry } from "../../types";

export function useAudit() {
  const { toast } = useApp();
  const [rows, setRows] = useState<AuditEntry[]>([]);
  const [category, setCategory] = useState("");
  const [onlyImportant, setOnlyImportant] = useState(false);
  const [q, setQ] = useState("");
  const [showRaw, setShowRaw] = useState(false);

  useEffect(() => {
    api.listAudit(500).then(setRows).catch((e) => toast(errText(e), "err"));
  }, [toast]);

  const categories = Array.from(new Set(rows.map((r) => r.category))).sort();
  const text = q.trim().toLowerCase();
  const shown = rows.filter(
    (r) =>
      (!category || r.category === category) &&
      (!onlyImportant || r.level === "warn" || r.level === "alert") &&
      (!text || `${r.title} ${r.summary} ${r.username ?? ""}`.toLowerCase().includes(text)),
  );

  return {
    category,
    setCategory,
    onlyImportant,
    setOnlyImportant,
    q,
    setQ,
    showRaw,
    setShowRaw,
    categories,
    shown,
  };
}

export type AuditModel = ReturnType<typeof useAudit>;
