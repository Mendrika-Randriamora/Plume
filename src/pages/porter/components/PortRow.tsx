import { useTranslation } from "react-i18next";
import { Button, ShieldCheck, X } from "@/core/ui";
import { Pin, PinOff } from "../icons";
import type { PortListRow, StopTarget } from "../types";

const STATUS_KEYS = {
  free: "porter.status.free",
  busy: "porter.status.busy",
} as const;

interface Props {
  row: PortListRow;
  /** Étiquette libre ou nom du processus qui occupe le port ; null si libre. */
  label: string | null;
  pinned: boolean;
  allowed: boolean;
  onTogglePin: (port: number) => void;
  onStop: (target: StopTarget) => void;
}

export function PortRow({ row, label, pinned, allowed, onTogglePin, onStop }: Props) {
  const { t } = useTranslation();
  const owner = row.representative;
  const stoppable = row.stoppable;
  const stopPid = stoppable?.pid ?? null;
  const protectedOwner = row.status === "busy" && owner?.system === true;
  const outgoing = row.entries.length > 0 && row.entries.every((entry) => !entry.listening);
  // Détail des sockets accessible au survol, pour ne pas perdre protocole et
  // adresse quand plusieurs sockets partagent le même numéro de port.
  const details = row.entries
    .map(
      (entry) =>
        `${entry.protocol.toUpperCase()} ${entry.address}:${entry.port}${
          entry.listening ? "" : ` → ${entry.remote}`
        }`,
    )
    .join("\n");

  return (
    <div className={`porter-row ${pinned ? "pinned" : ""}`}>
      {row.watched ? (
        <button
          type="button"
          className={`porter-pin ${pinned ? "pinned" : ""}`}
          onClick={() => onTogglePin(row.port)}
          title={t(pinned ? "porter.pin.unpin" : "porter.pin.pin", { port: row.port })}
          aria-label={t(pinned ? "porter.pin.unpin" : "porter.pin.pin", { port: row.port })}
          aria-pressed={pinned}
        >
          {pinned ? <PinOff size={14} /> : <Pin size={14} />}
        </button>
      ) : (
        <span aria-hidden="true" />
      )}

      <span className="porter-port" title={details}>
        {row.port}
      </span>
      <span className="porter-service ellipsis" title={label ?? ""}>
        {label ?? <span className="muted">—</span>}
      </span>
      <span className={`porter-badge ${row.status}`}>
        <span className={`porter-dot ${row.status}`} />
        {t(STATUS_KEYS[row.status])}
      </span>

      <span className="porter-process">
        {owner ? (
          <>
            <span className="ellipsis" title={owner.process ?? ""}>
              {owner.process ?? t("porter.process.unknown")}
            </span>
            <span className="row gap">
              {owner.pid !== null && (
                <span className="muted small nowrap">
                  {t("porter.process.pid", { pid: owner.pid })}
                </span>
              )}
              {outgoing && <span className="chip muted small">{t("porter.outgoing")}</span>}
            </span>
          </>
        ) : (
          <span className="muted small">—</span>
        )}
      </span>

      <span className="porter-actions">
        {stoppable && stopPid !== null ? (
          <Button
            variant="ghost"
            icon={X}
            className="icon-btn porter-stop"
            disabled={!allowed}
            onClick={() =>
              onStop({
                pid: stopPid,
                port: row.port,
                name: stoppable.process ?? t("porter.process.unknown"),
              })
            }
            aria-label={t("porter.stop.aria", { port: row.port })}
            title={t("porter.stop.aria", { port: row.port })}
          />
        ) : protectedOwner ? (
          <span
            className="porter-protected"
            title={t("porter.process.systemHint")}
            aria-label={t("porter.process.systemHint")}
          >
            <ShieldCheck size={15} />
          </span>
        ) : (
          <span className="muted small">—</span>
        )}
      </span>
    </div>
  );
}
