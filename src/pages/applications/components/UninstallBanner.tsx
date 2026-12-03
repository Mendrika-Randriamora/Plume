import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useNav } from "@/core/layout/nav";
import { hasKey, translate } from "@/core/i18n";
import {
  useNotifications,
  type NotificationInput,
} from "@/core/notifications/NotificationProvider";
import { useUninstall, type UninstallStep } from "../live";

const STEP_KEYS: Record<UninstallStep, string> = {
  removing: "applications.uninstallNotification.removing",
  waiting: "applications.uninstallNotification.waiting",
  refreshing: "applications.uninstallNotification.refreshing",
};

/** Un code d'erreur Rust est traduit ; un message brut est affiché tel quel. */
function errorMessage(code: string | null): string | undefined {
  if (!code) return undefined;
  const key = `errors.${code}`;
  return hasKey(key) ? translate(key) : code;
}

/** Suit chaque étape d'une désinstallation dans une notification globale. */
export function UninstallBanner() {
  const { t } = useTranslation();
  const { phase, step, appName, error } = useUninstall();
  const { go } = useNav();
  const { notify, update, dismiss } = useNotifications();
  const notificationId = useRef<string | null>(null);
  const lastKey = useRef<string>("");

  useEffect(() => {
    // Une même étape ne doit pas recréer de bulle (changement de langue, etc.).
    const key = `${phase}:${step ?? ""}:${appName ?? ""}:${error ?? ""}`;
    if (lastKey.current === key) return;
    lastKey.current = key;

    const viewApplications = {
      label: t("applications.uninstallNotification.view"),
      onClick: () => go("applications"),
    };

    const show = (input: NotificationInput) => {
      if (notificationId.current) update(notificationId.current, input);
      else notificationId.current = notify(input);
    };

    if (phase === "running") {
      show({
        tone: "info",
        title: appName
          ? t("applications.uninstallNotification.title", { name: appName })
          : t("applications.uninstallNotification.genericTitle"),
        message: translate(STEP_KEYS[step ?? "removing"]),
        busy: true,
        dismissible: false,
        action: viewApplications,
      });
      return;
    }

    if (phase === "done" || phase === "error") {
      const failed = phase === "error";
      show({
        tone: failed ? "error" : "success",
        title: t(
          failed
            ? "applications.uninstallNotification.errorTitle"
            : "applications.uninstallNotification.doneTitle",
        ),
        message: failed
          ? errorMessage(error) ?? t("applications.uninstallNotification.errorText")
          : t("applications.uninstallNotification.doneText", { name: appName ?? "" }),
        busy: false,
        dismissible: true,
        action: viewApplications,
      });
      notificationId.current = null;
      return;
    }

    if (notificationId.current) {
      dismiss(notificationId.current);
      notificationId.current = null;
    }
  }, [phase, step, appName, error, go, notify, update, dismiss, t]);

  return null;
}
