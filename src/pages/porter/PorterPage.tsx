import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Button,
  Card,
  Empty,
  Loading,
  Notice,
  PageHeader,
  RefreshCw,
  Search,
  Settings,
  X,
} from "@/core/ui";
import { usePolling } from "@/core/live";
import {
  useNotifications,
  type NotificationInput,
} from "@/core/notifications/NotificationProvider";
import { usePermission, useSettings } from "@/core/settings/SettingsProvider";
import { listPorts, stopPortProcess } from "./api";
import { DEFAULT_WATCHED_PORTS, loadConfig, MAX_PINNED, saveConfig } from "./storage";
import { Plug } from "./icons";
import { PortRow } from "./components/PortRow";
import { StopDialog } from "./components/StopDialog";
import { WatchedPortsDialog } from "./components/WatchedPortsDialog";
import { Credit } from "./components/Credit";
import type {
  PortEntry,
  PortListRow,
  PortOwner,
  PortStatus,
  PorterConfig,
  StopTarget,
  WatchedPort,
} from "./types";

const FILTER_ORDER: readonly PortStatus[] = ["free", "busy"];

const STATUS_KEYS = {
  free: "porter.status.free",
  busy: "porter.status.busy",
} as const;

/**
 * Nom affiché dans la colonne Service.
 *
 * Le nom du processus qui occupe le port prime toujours. Une étiquette libre
 * n'est visible que tant que le processus auquel elle a été rattachée tourne ;
 * elle disparaît ensuite.
 */
function displayLabel(watched: WatchedPort | null, row: PortListRow | null): string | null {
  const owner = row?.representative ?? null;
  if (watched?.label && watched.labelPid !== null && owner?.pid === watched.labelPid) {
    return watched.label;
  }
  return owner?.process ?? null;
}

export function PorterPage() {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const allowed = usePermission("systemChanges");
  const { notify, dismiss } = useNotifications();

  const [config, setConfig] = useState<PorterConfig>(loadConfig);
  const [entries, setEntries] = useState<PortEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [refreshing, setRefreshing] = useState(false);
  const [stopTarget, setStopTarget] = useState<StopTarget | null>(null);
  const [stopBusy, setStopBusy] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const searchRef = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const stopRunning = useRef(false);
  /** Notification de retour d'action, pour la remplacer au lieu de l'empiler. */
  const noticeId = useRef<string | null>(null);
  /** Notification d'annulation du dernier désépinglage. */
  const undoPin = useRef<{ port: number; id: string } | null>(null);
  const interval = settings.refreshInterval;

  useEffect(() => {
    saveConfig(config);
  }, [config]);

  /** Affiche un retour d'action dans la pile de notifications globale. */
  const showNotice = useCallback(
    (input: NotificationInput) => {
      // Un seul retour à la fois : le nouveau remplace le précédent.
      if (noticeId.current) dismiss(noticeId.current);
      noticeId.current = notify(input);
      return noticeId.current;
    },
    [dismiss, notify],
  );

  const dismissNotice = useCallback(() => {
    if (!noticeId.current) return;
    dismiss(noticeId.current);
    noticeId.current = null;
  }, [dismiss]);

  /** Ferme la notification d'annulation du dernier désépinglage. */
  const clearUndoPin = useCallback(() => {
    if (!undoPin.current) return;
    const { id } = undoPin.current;
    dismiss(id);
    if (noticeId.current === id) noticeId.current = null;
    undoPin.current = null;
  }, [dismiss]);

  const load = useCallback(
    async (includeOutgoing?: boolean) => {
      const id = ++request.current;
      try {
        const list = await listPorts(includeOutgoing ?? config.includeOutgoing);
        if (id !== request.current) return;
        setEntries(list);
        setError(null);
      } catch (caught) {
        if (id !== request.current) return;
        setError((caught as Error).message);
      }
    },
    [config.includeOutgoing],
  );

  usePolling(() => {
    void load();
  }, interval);

  useEffect(() => {
    const editable = (target: EventTarget | null) => {
      if (!(target instanceof HTMLElement)) return false;
      return (
        target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable
      );
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (settingsOpen || stopTarget) return;
      if (event.key === "Escape" && query) {
        setQuery("");
        searchRef.current?.blur();
        return;
      }
      if (event.key !== "/" || editable(event.target)) return;
      event.preventDefault();
      searchRef.current?.focus();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [settingsOpen, stopTarget, query]);

  const refresh = async () => {
    setRefreshing(true);
    await load();
    setRefreshing(false);
  };

  const changeIncludeOutgoing = (value: boolean) => {
    setConfig((current) => ({ ...current, includeOutgoing: value }));
    void load(value);
  };

  const search = query.trim().toLowerCase();

  const matches = useCallback(
    (port: number, status: PortStatus, ...terms: (string | null)[]) => {
      if (!search) return config.filters[status];
      // Une recherche explicite doit pouvoir révéler un port libre même quand
      // le filtre « Libre » est masqué : trouvé = occupé, absent = libre.
      return (
        String(port).includes(search) ||
        terms.some((term) => (term ?? "").toLowerCase().includes(search))
      );
    },
    [config.filters, search],
  );

  /** Une ligne par numéro de port : surveillé ou simplement découvert. */
  const rows = useMemo<PortListRow[]>(() => {
    const byPort = new Map<number, PortEntry[]>();
    for (const entry of entries ?? []) {
      const list = byPort.get(entry.port);
      if (list) list.push(entry);
      else byPort.set(entry.port, [entry]);
    }

    const watchedByPort = new Map(config.watched.map((item) => [item.port, item]));
    const ports = new Set<number>([...watchedByPort.keys(), ...byPort.keys()]);

    return [...ports].map((port) => {
      const list = byPort.get(port) ?? [];
      // Une socket en écoute représente le port en priorité ; les connexions
      // sortantes ne servent de repli que si elles sont affichées.
      const listening = list.filter((entry) => entry.listening);
      const primary = listening.length > 0 ? listening : list;
      const stoppable = primary.find((entry) => !entry.system && entry.pid !== null) ?? null;
      // Un port présent dans `ss` est occupé ; absent, il est libre. La
      // protection éventuelle du processus ne change pas cet état.
      const status: PortStatus = list.length === 0 ? "free" : "busy";
      return {
        port,
        watched: watchedByPort.get(port) ?? null,
        entries: list,
        status,
        representative: stoppable ?? primary[0] ?? null,
        stoppable,
      };
    });
  }, [entries, config.watched]);

  /** Processus qui tient actuellement chaque port affiché. */
  const owners = useMemo(() => {
    const map = new Map<number, PortOwner>();
    for (const row of rows) {
      const owner = row.representative;
      // Seule une socket en écoute peut porter une étiquette : une connexion
      // sortante n'« occupe » pas le port au sens de la page.
      if (owner?.listening && owner.pid !== null) {
        map.set(row.port, { pid: owner.pid, process: owner.process });
      }
    }
    return map;
  }, [rows]);

  // Une étiquette libre est rattachée à un PID : dès que ce processus libère le
  // port, l'étiquette est effacée au lieu de survivre à son propriétaire.
  useEffect(() => {
    if (!entries) return;
    const live = new Set<string>();
    for (const entry of entries) {
      if (entry.listening && entry.pid !== null) live.add(`${entry.port}:${entry.pid}`);
    }
    setConfig((current) => {
      let changed = false;
      const watched = current.watched.map((item) => {
        if (!item.label || item.labelPid === null) return item;
        if (live.has(`${item.port}:${item.labelPid}`)) return item;
        changed = true;
        return { ...item, label: null, labelPid: null };
      });
      return changed ? { ...current, watched } : current;
    });
  }, [entries]);

  const visibleRows = useMemo(() => {
    const filtered = rows.filter((row) => {
      const representative = row.representative;
      return matches(
        row.port,
        row.status,
        representative?.process ?? null,
        displayLabel(row.watched, row),
        representative?.protocol ?? null,
        representative?.address ?? null,
      );
    });
    const pinnedSet = new Set(config.pinned);
    const pinned = config.pinned
      .map((port) => filtered.find((row) => row.port === port))
      .filter((row): row is PortListRow => row !== undefined);
    const rest = filtered
      .filter((row) => !pinnedSet.has(row.port))
      .sort((a, b) => a.port - b.port);
    return [...pinned, ...rest];
  }, [rows, matches, config.pinned]);

  const toggleFilter = (key: PortStatus) => {
    setConfig((current) => ({
      ...current,
      filters: { ...current.filters, [key]: !current.filters[key] },
    }));
  };

  /** Remet un port désépinglé à sa position d'origine, si c'est encore possible. */
  const restorePin = (port: number, index: number) => {
    setConfig((current) => {
      if (!current.watched.some((item) => item.port === port)) return current;
      if (current.pinned.includes(port) || current.pinned.length >= MAX_PINNED) return current;
      const pinned = [...current.pinned];
      pinned.splice(Math.min(index, pinned.length), 0, port);
      return { ...current, pinned };
    });
  };

  const togglePin = (port: number) => {
    if (config.pinned.includes(port)) {
      const index = config.pinned.indexOf(port);
      setConfig((current) => ({
        ...current,
        pinned: current.pinned.filter((value) => value !== port),
      }));
      clearUndoPin();
      const id = showNotice({
        tone: "info",
        title: t("porter.pin.undo", { port }),
        action: {
          label: t("porter.pin.undoAction"),
          onClick: () => {
            restorePin(port, index);
            dismiss(id);
            if (noticeId.current === id) noticeId.current = null;
            if (undoPin.current?.id === id) undoPin.current = null;
          },
        },
      });
      undoPin.current = { port, id };
      return;
    }

    if (config.pinned.length >= MAX_PINNED) {
      showNotice({
        tone: "warning",
        title: t("porter.notice.pinTitle"),
        message: t("porter.pin.limit", { count: MAX_PINNED }),
      });
      return;
    }

    clearUndoPin();
    setConfig((current) =>
      current.pinned.includes(port)
        ? current
        : { ...current, pinned: [...current.pinned, port] },
    );
  };

  const addWatched = (port: number, label: string | null) => {
    if (config.watched.some((item) => item.port === port)) return false;
    // Sans processus propriétaire, une étiquette n'aurait aucune durée de vie :
    // on l'ignore et la colonne Service affichera simplement le processus.
    const owner = owners.get(port) ?? null;
    const text = label && label.trim() && owner ? label : null;
    const labelPid = text && owner ? owner.pid : null;
    setConfig((current) => ({
      ...current,
      watched: [...current.watched, { port, label: text, labelPid }],
    }));
    showNotice({
      tone: "success",
      title: t("porter.notice.settingsTitle"),
      message: t("porter.settings.added", { port }),
    });
    return true;
  };

  const removeWatched = (port: number) => {
    setConfig((current) => ({
      ...current,
      watched: current.watched.filter((item) => item.port !== port),
      pinned: current.pinned.filter((value) => value !== port),
    }));
    if (undoPin.current?.port === port) clearUndoPin();
    showNotice({
      tone: "info",
      title: t("porter.notice.settingsTitle"),
      message: t("porter.settings.removed", { port }),
    });
  };

  const setWatchedLabel = (port: number, label: string | null) => {
    const owner = owners.get(port) ?? null;
    const text = label && label.trim() && owner ? label : null;
    const labelPid = text && owner ? owner.pid : null;
    setConfig((current) => ({
      ...current,
      watched: current.watched.map((item) =>
        item.port === port ? { ...item, label: text, labelPid } : item,
      ),
    }));
  };

  const resetWatched = () => {
    setConfig((current) => ({
      ...current,
      watched: DEFAULT_WATCHED_PORTS.map((port) => ({
        port,
        label: null,
        labelPid: null,
      })),
      pinned: current.pinned.filter((port) => DEFAULT_WATCHED_PORTS.includes(port)),
    }));
    clearUndoPin();
  };

  const requestStop = (target: StopTarget) => {
    if (!allowed) return;
    dismissNotice();
    setStopTarget(target);
  };

  const runStop = async (target: StopTarget, elevate: boolean): Promise<void> => {
    // Une notification peut relancer l'élévation : on évite les doublons.
    if (stopRunning.current) return;
    stopRunning.current = true;
    setStopBusy(true);
    dismissNotice();
    try {
      const outcome = await stopPortProcess(target.pid, elevate);
      setStopTarget(null);

      switch (outcome.status) {
        case "stopped":
          showNotice({
            tone: "success",
            title: t("porter.notice.stoppedTitle"),
            message: t("porter.stop.success", { name: target.name, pid: target.pid }),
          });
          await load();
          break;
        case "permissionDenied":
          showNotice({
            tone: "error",
            title: t("porter.notice.permissionTitle"),
            message: t("porter.stop.permission"),
            action: {
              label: t("porter.stop.elevate"),
              onClick: () => void runStop(target, true),
            },
          });
          break;
        case "elevationCancelled":
          showNotice({ tone: "error", title: t("porter.notice.errorTitle"), message: t("porter.stop.cancelled") });
          break;
        case "elevationUnavailable":
          showNotice({ tone: "error", title: t("porter.notice.errorTitle"), message: t("porter.stop.unavailable") });
          break;
        case "protected":
          showNotice({ tone: "error", title: t("porter.notice.errorTitle"), message: t("porter.stop.protected") });
          break;
        case "notFound":
          showNotice({ tone: "error", title: t("porter.notice.errorTitle"), message: t("porter.stop.notFound") });
          await load();
          break;
        case "timeout":
          showNotice({ tone: "error", title: t("porter.notice.errorTitle"), message: t("porter.stop.timeout") });
          break;
        case "unsupported":
          showNotice({ tone: "error", title: t("porter.notice.errorTitle"), message: t("porter.stop.unsupported") });
          break;
        case "failed":
          showNotice({ tone: "error", title: t("porter.notice.errorTitle"), message: t("porter.stop.failed") });
          break;
      }
    } catch (caught) {
      setStopTarget(null);
      showNotice({ tone: "error", title: t("porter.notice.errorTitle"), message: (caught as Error).message });
    } finally {
      stopRunning.current = false;
      setStopBusy(false);
    }
  };

  const emptyText =
    rows.length === 0
      ? t("porter.empty")
      : search
        ? t("porter.emptyFiltered", { query: query.trim() })
        : t("porter.emptyFilters");

  return (
    <>
      <PageHeader
        title={t("porter.title")}
        subtitle={t("porter.subtitle", { seconds: interval / 1000 })}
        action={
          <Button variant="ghost" icon={RefreshCw} busy={refreshing} onClick={() => void refresh()}>
            {t("common.refresh")}
          </Button>
        }
      />

      {!allowed && <Notice>{t("common.systemChangesDisabled")}</Notice>}
      {error && <Notice>{error}</Notice>}

      <div className="toolbar porter-toolbar">
        <div className="proc-search porter-search">
          <Search size={15} strokeWidth={1.75} />
          <input
            ref={searchRef}
            type="text"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                setQuery("");
                event.currentTarget.blur();
              }
            }}
            placeholder={t("porter.search.placeholder")}
            aria-label={t("porter.search.placeholder")}
            aria-keyshortcuts="/"
          />
          {query && (
            <button
              type="button"
              className="proc-search-clear"
              onClick={() => setQuery("")}
              title={t("porter.search.clear")}
              aria-label={t("porter.search.clear")}
            >
              <X size={14} />
            </button>
          )}
        </div>

        <div className="row gap porter-tools">
          <div className="row gap porter-filters" role="group" aria-label={t("porter.filters.title")}>
            {FILTER_ORDER.map((key) => (
              <button
                key={key}
                type="button"
                className={`chip-button ${config.filters[key] ? "on" : ""}`}
                aria-pressed={config.filters[key]}
                onClick={() => toggleFilter(key)}
              >
                <span className={`porter-dot ${key}`} />
                {t(STATUS_KEYS[key])}
              </button>
            ))}
          </div>
          <label className="check small porter-outgoing">
            <input
              type="checkbox"
              checked={config.includeOutgoing}
              onChange={(event) => changeIncludeOutgoing(event.target.checked)}
            />
            {t("porter.includeOutgoing")}
          </label>
          <Button
            variant="ghost"
            icon={Settings}
            onClick={() => setSettingsOpen(true)}
            aria-label={t("porter.settings.title")}
            title={t("porter.settings.title")}
          />
        </div>
      </div>

      <Card>
        {entries === null ? (
          error ? (
            <Empty icon={Plug} text={t("porter.loadError")} />
          ) : (
            <Loading text={t("porter.loading")} />
          )
        ) : (
          <div className="porter-table">
            <div className="porter-row porter-head" role="row">
              <span aria-hidden="true" />
              <span>{t("porter.columns.port")}</span>
              <span>{t("porter.columns.service")}</span>
              <span>{t("porter.columns.status")}</span>
              <span>{t("porter.columns.process")}</span>
              <span>{t("porter.columns.actions")}</span>
            </div>

            {visibleRows.length === 0 ? (
              <Empty icon={Search} text={emptyText} />
            ) : (
              visibleRows.map((row) => (
                <PortRow
                  key={row.port}
                  row={row}
                  label={displayLabel(row.watched, row)}
                  pinned={config.pinned.includes(row.port)}
                  allowed={allowed}
                  onTogglePin={togglePin}
                  onStop={requestStop}
                />
              ))
            )}
          </div>
        )}
      </Card>

      <p className="muted small porter-privacy">{t("porter.privacy")}</p>
      <Credit
        onError={(message) =>
          showNotice({ tone: "error", title: t("porter.credit.errorTitle"), message })
        }
      />

      {settingsOpen && (
        <WatchedPortsDialog
          watched={config.watched}
          owners={owners}
          onAdd={addWatched}
          onRemove={removeWatched}
          onLabel={setWatchedLabel}
          onReset={resetWatched}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      {stopTarget && (
        <StopDialog
          target={stopTarget}
          busy={stopBusy}
          onConfirm={() => void runStop(stopTarget, false)}
          onCancel={() => setStopTarget(null)}
        />
      )}
    </>
  );
}
