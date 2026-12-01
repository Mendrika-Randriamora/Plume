import { useTranslation } from "react-i18next";
import { Stethoscope } from "@/core/ui";
import { useDiagnostic } from "./DiagnosticProvider";

interface Props {
  iconOnly: boolean;
  current: string;
  onSelect: (id: string) => void;
}

/**
 * Entrée « Diagnostic » de la barre latérale. Elle reste absente pendant le
 * délai configuré et réapparaît d'elle-même à l'expiration. Un clic ouvre la
 * page dédiée, qui contient le lancement et le résumé du relevé.
 */
export function DiagnosticEntry({ iconOnly, current, onSelect }: Props) {
  const { t } = useTranslation();
  const { state } = useDiagnostic();

  const visible = Boolean(state && (state.running || state.canStart));
  if (!visible) return null;

  return (
    <button
      className={`nav-item ${current === "diagnostic" ? "active" : ""}`}
      onClick={() => onSelect("diagnostic")}
      title={iconOnly ? t("diagnostic.title") : undefined}
      aria-label={iconOnly ? t("diagnostic.title") : undefined}
    >
      <Stethoscope size={18} strokeWidth={1.75} />
      <span>{t("diagnostic.title")}</span>
    </button>
  );
}
