import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useNav } from "@/core/layout/nav";
import { useNotifications } from "@/core/notifications/NotificationProvider";
import { useAppUpdate } from "./useAppUpdate";

/** Notification discrète affichée uniquement quand une nouvelle version de Plume existe. */
export function UpdateBanner() {
  const { t } = useTranslation();
  const { phase, update, allowed } = useAppUpdate(true);
  const { go } = useNav();
  const { notify, dismiss } = useNotifications();
  const notificationId = useRef<string | null>(null);

  useEffect(() => {
    if (phase === "available" && update && allowed) {
      if (notificationId.current) return;
      notificationId.current = notify({
        tone: "info",
        title: t("updater.notification.title"),
        message: t("updater.banner.available", { version: update.version }),
        action: {
          label: t("updater.banner.view"),
          onClick: () => go("updates"),
        },
      });
      return;
    }

    if (notificationId.current) {
      dismiss(notificationId.current);
      notificationId.current = null;
    }
  }, [phase, update, allowed, go, notify, dismiss, t]);

  return null;
}
