import { useState } from "react";

export type Tab = "verify" | "users" | "backups" | "profile" | "updates" | "audit";

export const TABS: { key: Tab; label: string }[] = [
  { key: "verify", label: "Verificación" },
  { key: "users", label: "Usuarios" },
  { key: "backups", label: "Respaldos" },
  { key: "profile", label: "Perfil del negocio" },
  { key: "updates", label: "Actualizaciones" },
  { key: "audit", label: "Bitácora" },
];

export function useSystem() {
  const [tab, setTab] = useState<Tab>("verify");
  return { tab, setTab };
}

export type SystemModel = ReturnType<typeof useSystem>;
