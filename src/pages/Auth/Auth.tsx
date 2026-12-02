import { useApp } from "../../context";
import LoginScreen from "./LoginScreen";
import SetupScreen from "./SetupScreen";

/** Puerta de entrada: pantalla de carga, configuración inicial o inicio de sesión. */
export default function Auth() {
  const { phase } = useApp();
  if (phase === "loading") return <div className="auth muted">Cargando…</div>;
  return phase === "setup" ? <SetupScreen /> : <LoginScreen />;
}
