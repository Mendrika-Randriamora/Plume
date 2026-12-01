import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useNav } from "@/core/layout/nav";
import { useNotifications, type NotificationInput } from "@/core/notifications/NotificationProvider";
import { useAppUpdate } from "./useAppUpdate";

/** Notification discrète affichée uniquement quand une nouvelle version de Plume existe. */
export function UpdateBanner() {
  const { t } = useTranslation();
  const { phase, update, allowed, error } = useAppUpdate(true);
  const { go } = useNav();
  const { notify, update: updateNotification, dismiss } = useNotifications();
  const notificationId = useRef<string | null>(null);
  const lastKey = useRef<string>("");

  useEffect(() => {
    // Une même étape ne doit pas recréer la bulle (changement de langue, etc.).
    const key = `${phase}:${error ?? ""}`;
    if (lastKey.current === key) return;
    lastKey.current = key;

    const viewUpdate = {
      label: t("updater.banner.view"),
      onClick: () => go("updates"),
    };

    const show = (input: NotificationInput) => {
      if (notificationId.current) updateNotification(notificationId.current, input);
      else notificationId.current = notify(input);
    };

    const close = () => {
      if (notificationId.current) dismiss(notificationId.current);
      notificationId.current = null;
    };

    if (phase === "installing") {
      show({
        tone: "info",
        title: t("updates.app.title"),
        message: t("updates.app.installing"),
        busy: true,
        dismissible: false,
      });
      return;
    }

    if (phase === "available" && update && allowed) {
      show(
        error
          ? {
            tone: "error",
            title: t("updater.notification.title"),
            message: error,
            busy: false,
            dismissible: true,
            action: viewUpdate,
          }
          : {
            tone: "info",
            title: t("updater.notification.title"),
            message: t("updater.banner.available", { version: update.version }),
            busy: false,
            dismissible: true,
            action: viewUpdate,
          },
      );
      return;
    }

    close();
  }, [phase, update, allowed, error, go, notify, updateNotification, dismiss, t]);

  return null;
}
