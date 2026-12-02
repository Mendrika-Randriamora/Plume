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
  ShieldCheck,
  X,
} from "@/core/ui";
import { usePolling } from "@/core/live";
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

interface NoticeState {
  kind: "success" | "error" | "info";
  text: string;
  elevate?: StopTarget;
}

export function PorterPage() {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const allowed = usePermission("systemChanges");

  const [config, setConfig] = useState<PorterConfig>(loadConfig);
  const [entries, setEntries] = useState<PortEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [refreshing, setRefreshing] = useState(false);
  const [stopTarget, setStopTarget] = useState<StopTarget | null>(null);
  const [stopBusy, setStopBusy] = useState(false);
  const [notice, setNotice] = useState<NoticeState | null>(null);
  const [undoPin, setUndoPin] = useState<{ port: number; index: number } | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const searchRef = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const interval = settings.refreshInterval;

  useEffect(() => {
    saveConfig(config);
  }, [config]);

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
    if (!notice || notice.kind === "error") return;
    const id = window.setTimeout(() => setNotice(null), 6000);
    return () => window.clearTimeout(id);
  }, [notice]);

  useEffect(() => {
    if (!undoPin) return;
    const id = window.setTimeout(() => setUndoPin(null), 6000);
    return () => window.clearTimeout(id);
  }, [undoPin]);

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

  const togglePin = (port: number) => {
    if (config.pinned.includes(port)) {
      const index = config.pinned.indexOf(port);
      setConfig((current) => ({
        ...current,
        pinned: current.pinned.filter((value) => value !== port),
      }));
      setUndoPin({ port, index });
      return;
    }

    if (config.pinned.length >= MAX_PINNED) {
      setNotice({ kind: "error", text: t("porter.pin.limit", { count: MAX_PINNED }) });
      return;
    }

    setConfig((current) =>
      current.pinned.includes(port)
        ? current
        : { ...current, pinned: [...current.pinned, port] },
    );
    setUndoPin(null);
  };

  const undoUnpin = () => {
    if (!undoPin) return;
    const { port, index } = undoPin;
    setConfig((current) => {
      if (!current.watched.some((item) => item.port === port)) return current;
      if (current.pinned.includes(port) || current.pinned.length >= MAX_PINNED) return current;
      const pinned = [...current.pinned];
      pinned.splice(Math.min(index, pinned.length), 0, port);
      return { ...current, pinned };
    });
    setUndoPin(null);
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
    setNotice({ kind: "success", text: t("porter.settings.added", { port }) });
    return true;
  };

  const removeWatched = (port: number) => {
    setConfig((current) => ({
      ...current,
      watched: current.watched.filter((item) => item.port !== port),
      pinned: current.pinned.filter((value) => value !== port),
    }));
    if (undoPin?.port === port) setUndoPin(null);
    setNotice({ kind: "info", text: t("porter.settings.removed", { port }) });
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
    setUndoPin(null);
  };

  const requestStop = (target: StopTarget) => {
    if (!allowed) return;
    setNotice(null);
    setStopTarget(target);
  };

  const runStop = async (target: StopTarget, elevate: boolean) => {
    setStopBusy(true);
    setNotice(null);
    try {
      const outcome = await stopPortProcess(target.pid, elevate);
      setStopTarget(null);

      switch (outcome.status) {
        case "stopped":
          setNotice({
            kind: "success",
            text: t("porter.stop.success", { name: target.name, pid: target.pid }),
          });
          await load();
          break;
        case "permissionDenied":
          setNotice({ kind: "error", text: t("porter.stop.permission"), elevate: target });
          break;
        case "elevationCancelled":
          setNotice({ kind: "error", text: t("porter.stop.cancelled") });
          break;
        case "elevationUnavailable":
          setNotice({ kind: "error", text: t("porter.stop.unavailable") });
          break;
        case "protected":
          setNotice({ kind: "error", text: t("porter.stop.protected") });
          break;
        case "notFound":
          setNotice({ kind: "error", text: t("porter.stop.notFound") });
          await load();
          break;
        case "timeout":
          setNotice({ kind: "error", text: t("porter.stop.timeout") });
          break;
        case "unsupported":
          setNotice({ kind: "error", text: t("porter.stop.unsupported") });
          break;
        case "failed":
          setNotice({ kind: "error", text: t("porter.stop.failed") });
          break;
      }
    } catch (caught) {
      setStopTarget(null);
      setNotice({ kind: "error", text: (caught as Error).message });
    } finally {
      setStopBusy(false);
    }
  };

  const elevateTarget = notice?.elevate ?? null;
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

      {notice && (
        <div className="notice row gap porter-notice" aria-live="polite">
          <span className="grow">{notice.text}</span>
          {elevateTarget && (
            <Button
              variant="ghost"
              icon={ShieldCheck}
              disabled={!allowed || stopBusy}
              busy={stopBusy}
              onClick={() => void runStop(elevateTarget, true)}
            >
              {t("porter.stop.elevate")}
            </Button>
          )}
          <Button
            variant="ghost"
            icon={X}
            onClick={() => setNotice(null)}
            aria-label={t("common.close")}
          />
        </div>
      )}

      {undoPin && (
        <div className="notice row gap porter-notice" aria-live="polite">
          <span className="grow">{t("porter.pin.undo", { port: undoPin.port })}</span>
          <Button variant="ghost" onClick={undoUnpin}>
            {t("porter.pin.undoAction")}
          </Button>
        </div>
      )}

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
      <Credit onError={(message) => setNotice({ kind: "error", text: message })} />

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
