import { createContext, ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api";
import { Toasts } from "./components";
import type { ToastItem, ToastKind } from "./components";
import { errText } from "./lib/errors";
import { checkForUpdates, getUpdateMode, installUpdate } from "./lib/updater";
import type { Settings, User } from "./types";

/** loading → (setup | login) → ready */
export type Phase = "loading" | "setup" | "login" | "ready";

interface AppCtx {
  phase: Phase;
  user: User | null;
  isAdmin: boolean;
  settings: Settings;
  reloadSettings: () => Promise<void>;
  money: (n: number) => string;
  toast: (msg: string, kind?: ToastKind) => void;
  /** Vuelve a consultar el estado (p. ej. después de restaurar un respaldo). */
  boot: () => Promise<void>;
  signedIn: (u: User) => Promise<void>;
  signOut: () => Promise<void>;
  /** Alias de `signOut` (lo usa App.tsx). */
  logout: () => Promise<void>;
}

const Ctx = createContext<AppCtx | null>(null);

export function useApp(): AppCtx {
  const v = useContext(Ctx);
  if (!v) throw new Error("useApp debe usarse dentro de AppProvider");
  return v;
}

export function AppProvider({ children }: { children: ReactNode }) {
  const [phase, setPhase] = useState<Phase>("loading");
  const [user, setUser] = useState<User | null>(null);
  const [settings, setSettings] = useState<Settings>({});
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const toast = useCallback((msg: string, kind: ToastKind = "ok") => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, msg, kind }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "err" ? 6000 : 2500);
  }, []);

  const reloadSettings = useCallback(async () => {
    try {
      setSettings(await api.getSettings());
    } catch (e) {
      toast(String(e), "err");
    }
  }, [toast]);

  const boot = useCallback(async () => {
    try {
      if (await api.needsSetup()) {
        setUser(null);
        setPhase("setup");
        return;
      }
      const u = await api.currentUser();
      setUser(u);
      if (u) {
        await reloadSettings();
        setPhase("ready");
      } else {
        setPhase("login");
      }
    } catch (e) {
      toast(String(e), "err");
      setPhase("login");
    }
  }, [reloadSettings, toast]);

  useEffect(() => {
    boot();
  }, [boot]);

  // Comprobación de actualizaciones al iniciar. Solo se ejecuta si el equipo la
  // activó (Sistema → Actualizaciones); por defecto está apagada y no hay red.
  const updateCheckDone = useRef(false);
  useEffect(() => {
    if (phase !== "ready" || updateCheckDone.current) return;
    const mode = getUpdateMode();
    if (mode === "off") return;
    updateCheckDone.current = true;
    let cancelled = false;

    (async () => {
      try {
        const update = await checkForUpdates();
        if (cancelled) {
          await update?.close().catch(() => {});
          return;
        }
        if (!update) return;
        if (mode === "check") {
          toast(`Actualización ${update.version} disponible (Sistema → Actualizaciones)`);
          await update.close().catch(() => {});
          return;
        }
        toast(`Instalando VYRA ${update.version}. La aplicación se reiniciará.`);
        await installUpdate(update);
      } catch (e) {
        if (!cancelled) toast(`No se pudo comprobar actualizaciones: ${errText(e)}`, "err");
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [phase, toast]);

  const signedIn = useCallback(
    async (u: User) => {
      setUser(u);
      await reloadSettings();
      setPhase("ready");
    },
    [reloadSettings],
  );

  const signOut = useCallback(async () => {
    try {
      await api.logout();
    } catch {
      /* la sesión local se cierra de todos modos */
    }
    setUser(null);
    setSettings({});
    setPhase("login");
  }, []);

  const money = useMemo(() => {
    let fmt: Intl.NumberFormat;
    try {
      fmt = new Intl.NumberFormat("es-MX", { style: "currency", currency: settings.currency || "MXN" });
    } catch {
      fmt = new Intl.NumberFormat("es-MX", { style: "currency", currency: "MXN" });
    }
    return (cents: number) => fmt.format(cents / 100); // los importes llegan en centavos
  }, [settings.currency]);

  return (
    <Ctx.Provider
      value={{
        phase,
        user,
        isAdmin: user?.role === "admin",
        settings,
        reloadSettings,
        money,
        toast,
        boot,
        signedIn,
        signOut,
        logout: signOut,
      }}
    >
      {children}
      <Toasts items={toasts} />
    </Ctx.Provider>
  );
}
