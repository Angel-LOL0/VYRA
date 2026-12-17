import { Component, type ErrorInfo, type ReactNode } from "react";

type Props = { children: ReactNode };
type State = { error: Error | null };

/**
 * Última red de seguridad de la interfaz: si una pantalla lanza un error de
 * renderizado, en lugar de dejar una ventana en blanco se muestra una salida
 * clara con dos opciones (reintentar o reiniciar). No envía nada a la red.
 */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    // Sin telemetría: el detalle queda en la consola local para diagnóstico.
    console.error("Error no controlado en la interfaz", error, info.componentStack);
  }

  private retry = () => this.setState({ error: null });
  private reload = () => window.location.reload();

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;

    return (
      <div className="crash-screen" role="alert">
        <div className="panel crash-card">
          <h2>Algo salió mal</h2>
          <p className="muted">
            La pantalla encontró un error inesperado. Si ya cobraste, la venta
            quedó registrada en la base de datos; puedes reintentar sin cerrar
            el programa.
          </p>
          <pre className="crash-detail">{error.message || String(error)}</pre>
          <div className="crash-actions">
            <button type="button" className="btn" onClick={this.retry}>
              Reintentar
            </button>
            <button type="button" className="btn primary" onClick={this.reload}>
              Reiniciar la aplicación
            </button>
          </div>
          <small className="muted">
            Si el error vuelve a aparecer, cierra y abre VYRA. Antes de
            reinstalar, guarda una copia de la carpeta de datos.
          </small>
        </div>
      </div>
    );
  }
}
