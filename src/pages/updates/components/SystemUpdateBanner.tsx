import { useTranslation } from "react-i18next";
import { Loader2 } from "@/core/ui";
import { useNav } from "@/core/layout/nav";
import { useSystemUpdate } from "../live";

/** Reste visible sur toutes les pages pendant une recherche ou une mise à jour système. */
export function SystemUpdateBanner() {
  const { t } = useTranslation();
  const { phase } = useSystemUpdate();
  const { go } = useNav();

  if (phase !== "checking" && phase !== "updating") return null;

  const updating = phase === "updating";

  return (
    <button className="notice update-banner row gap" onClick={() => go("updates")}>
      <Loader2 size={16} className="spin" strokeWidth={1.75} />
      <span className="grow">
        {t(updating ? "updates.system.banner.updating" : "updates.system.banner.checking")}
      </span>
      <span className="small muted nowrap">{t("updates.system.banner.view")}</span>
    </button>
  );
}
