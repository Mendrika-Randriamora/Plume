import { Copy, Minus, Square, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Button } from "@/core/ui";
import { useMaximized } from "./useMaximized";

/**
 * Barre de titre personnalisée : simple calque flottant au-dessus du contenu.
 * Elle ne réserve aucune hauteur dans la mise en page ; seule la zone de drag
 * reste active, les trois commandes de fenêtre sont posées en haut à droite.
 */
export function TitleBar() {
  const { t } = useTranslation();
  const maximized = useMaximized();
  const window = getCurrentWindow();

  const labels = {
    minimize: t("common.minimize"),
    maximize: t("common.maximize"),
    restore: t("common.restore"),
    close: t("common.close"),
  };

  const maximizeIcon = maximized ? Copy : Square;

  return (
    <header className="title-bar" data-tauri-drag-region>
      <div className="title-bar-actions">
        <Button
          icon={Minus}
          variant="ghost"
          className="title-bar-btn"
          onClick={() => void window.minimize()}
          aria-label={labels.minimize}
          title={labels.minimize}
        />
        <Button
          icon={maximizeIcon}
          variant="ghost"
          className="title-bar-btn"
          onClick={() => void window.toggleMaximize()}
          aria-label={maximized ? labels.restore : labels.maximize}
          title={maximized ? labels.restore : labels.maximize}
        />
        <Button
          icon={X}
          variant="ghost"
          className="title-bar-btn close"
          onClick={() => void window.close()}
          aria-label={labels.close}
          title={labels.close}
        />
      </div>
    </header>
  );
}
