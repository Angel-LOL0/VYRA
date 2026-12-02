import { Banner } from "../../components";
import { useProfile } from "./useProfile";

export default function ProfileTab() {
  const model = useProfile();

  return (
    <div className="panel form-col">
      <h3>Perfil del negocio</h3>
      <p className="muted">
        Un perfil lleva tu catálogo (productos, categorías, precios), clientes y ajustes a otra instalación. Al importar se
        FUSIONA con lo existente: no se borra nada, a los productos que ya existen (mismo SKU, código o nombre) solo se les
        actualizan precio, costo, mínimo, impuesto y categoría, y sus existencias reales nunca se pisan. No incluye ventas ni
        usuarios.
      </p>
      <div className="toolbar">
        <button className="btn" onClick={model.exportProfile}>
          Exportar perfil…
        </button>
        <button className="btn primary" onClick={model.importProfile}>
          Importar perfil…
        </button>
      </div>
      {model.report && (
        <Banner ok>
          Importado: {model.report.productsAdded} productos nuevos, {model.report.productsUpdated} actualizados,{" "}
          {model.report.categoriesAdded} categorías nuevas, {model.report.customersAdded} clientes nuevos, {model.report.settingsUpdated} ajustes.
        </Banner>
      )}
    </div>
  );
}
