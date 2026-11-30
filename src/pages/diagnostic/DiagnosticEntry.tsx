import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Stethoscope } from "@/core/ui";
import { DiagnosticDialog } from "./DiagnosticDialog";
import { useDiagnostic } from "./useDiagnostic";

interface Props {
  iconOnly: boolean;
}

/**
 * Entrée « Diagnostic » de la barre latérale. Elle reste absente pendant le
 * délai de 5 heures et réapparaît d'elle-même à l'expiration.
 */
export function DiagnosticEntry({ iconOnly }: Props) {
  const { t } = useTranslation();
  const controller = useDiagnostic();
  const [open, setOpen] = useState(false);

  const visible = Boolean(controller.state && (controller.state.running || controller.state.canStart));

  // Un relevé terminé ou annulé laisse un résultat affiché : on le remet à zéro
  // à la fermeture pour que la prochaine ouverture propose un nouveau relevé.
  const close = () => {
    setOpen(false);
    if (!controller.state?.running) controller.reset();
  };

  if (!visible && !open) return null;

  return (
    <>
      {visible && (
        <button
          className="nav-item"
          onClick={() => setOpen(true)}
          title={iconOnly ? t("diagnostic.title") : undefined}
          aria-label={iconOnly ? t("diagnostic.title") : undefined}
        >
          <Stethoscope size={18} strokeWidth={1.75} />
          <span>{t("diagnostic.title")}</span>
        </button>
      )}
      {open && <DiagnosticDialog controller={controller} onClose={close} />}
    </>
  );
}
