import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useNav } from "@/core/layout/nav";
import {
  useNotifications,
  type NotificationInput,
} from "@/core/notifications/NotificationProvider";
import { useSystemUpdate } from "../live";

/** Suit la recherche et la mise à jour système dans une notification globale. */
export function SystemUpdateBanner() {
  const { t } = useTranslation();
  const { phase, error } = useSystemUpdate();
  const { go } = useNav();
  const { notify, update, dismiss } = useNotifications();
  const notificationId = useRef<string | null>(null);
  const lastKey = useRef<string>("");

  useEffect(() => {
    // Une même étape ne doit pas recréer de bulle (changement de langue, etc.).
    const key = `${phase}:${error ?? ""}`;
    if (lastKey.current === key) return;
    lastKey.current = key;

    const openUpdates = {
      label: t("updates.system.banner.view"),
      onClick: () => go("updates"),
    };

    if (phase === "checking" || phase === "updating") {
      const updating = phase === "updating";
      const input: NotificationInput = {
        tone: "info",
        title: t(
          updating
            ? "updates.system.notification.updatingTitle"
            : "updates.system.notification.checkingTitle",
        ),
        message: t(
          updating ? "updates.system.banner.updating" : "updates.system.banner.checking",
        ),
        busy: true,
        dismissible: false,
        action: openUpdates,
      };
      if (notificationId.current) update(notificationId.current, input);
      else notificationId.current = notify(input);
      return;
    }

    if (phase === "done" || error) {
      const failed = Boolean(error);
      const input: NotificationInput = {
        tone: failed ? "error" : "success",
        title: t(
          failed
            ? "updates.system.notification.errorTitle"
            : "updates.system.notification.doneTitle",
        ),
        message: failed ? error ?? undefined : t("updates.system.notification.doneText"),
        busy: false,
        dismissible: true,
        action: openUpdates,
      };
      if (notificationId.current) {
        update(notificationId.current, input);
        notificationId.current = null;
      } else {
        notify(input);
      }
      return;
    }

    if (notificationId.current) {
      dismiss(notificationId.current);
      notificationId.current = null;
    }
  }, [phase, error, go, notify, update, dismiss, t]);

  return null;
}
