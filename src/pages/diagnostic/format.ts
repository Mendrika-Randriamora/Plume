import i18n, { translate } from "@/core/i18n";

/** Durée courte lisible : « 45 s », « 2 min », « 1 min 30 s ». */
export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const minutes = Math.floor(total / 60);
  const secs = total % 60;

  if (minutes === 0) {
    return translate("diagnostic.duration.seconds", { seconds: secs });
  }
  if (secs === 0) {
    return translate("diagnostic.duration.minutes", { minutes });
  }
  return translate("diagnostic.duration.minutesSeconds", { minutes, seconds: secs });
}

/** Temps restant, avec les heures quand le délai configuré est en cours. */
export function formatRemaining(seconds: number): string {
  const total = Math.max(0, Math.ceil(seconds));
  const totalMinutes = Math.ceil(total / 60);
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;

  if (hours > 0) {
    return translate("diagnostic.duration.hoursMinutes", { hours, minutes });
  }
  return formatDuration(total);
}

/** Nom du fichier, sans son dossier. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** Date et heure locales du relevé, dans la langue courante. */
export function formatMoment(unixSecs: number): string {
  return new Intl.DateTimeFormat(i18n.language, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(unixSecs * 1000));
}
