import { useCallback, useEffect, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import {
  Button,
  Card,
  ConfirmButton,
  Download,
  Loading,
  Notice,
  RefreshCw,
  Search,
  Trash2,
  X,
} from "@/core/ui";
import {
  cleanPackages,
  getPackageManagerInfo,
  installPackage,
  searchPackages,
  updateAllPackages,
} from "../api";
import type { PackageManagerInfo, PackageSearchResult } from "../types";

interface Props {
  allowed: boolean;
  onChanged: () => void | Promise<void>;
}

type Feedback = { tone: "success" | "error"; text: string };

/**
 * Outils propres à Arch / Omarchy. Le composant ne rend rien sur les autres
 * distributions : la page Applications reste strictement identique ailleurs.
 */
export function PackageTools({ allowed, onChanged }: Props) {
  const { t } = useTranslation();
  const [info, setInfo] = useState<PackageManagerInfo | null>(null);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<PackageSearchResult[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [installing, setInstalling] = useState<string | null>(null);
  const [updating, setUpdating] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [feedback, setFeedback] = useState<Feedback | null>(null);

  useEffect(() => {
    let cancelled = false;
    getPackageManagerInfo()
      .then((next) => {
        if (!cancelled) setInfo(next);
      })
      .catch(() => {
        if (!cancelled) setInfo(null);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const busy = searching || updating || cleaning || installing !== null;

  const errorText = useCallback(
    (error: unknown, fallback: string): string => {
      const code = error instanceof Error ? error.message : "";
      switch (code) {
        case "invalid_query":
          return t("applications.arch.errors.invalidQuery");
        case "invalid_package_name":
          return t("applications.arch.errors.invalidPackage");
        case "yay_missing":
          return t("applications.arch.errors.yayMissing");
        case "package_not_found":
          return t("applications.arch.errors.packageNotFound");
        case "unsupported_package_manager":
          return t("applications.arch.errors.unsupported");
        case "permission_denied":
          return t("applications.arch.errors.permission");
        default:
          // `call` a déjà traduit les codes connus globalement (pkexec, etc.) ;
          // on ne remplace que les codes bruts restants par un message dédié.
          return /^[a-z0-9_]+$/.test(code) || code === "" ? fallback : code;
      }
    },
    [t],
  );

  const handleSearch = useCallback(
    async (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const value = query.trim();
      if (value === "") {
        setResults(null);
        setFeedback(null);
        return;
      }

      setSearching(true);
      setFeedback(null);
      try {
        setResults(await searchPackages(value));
      } catch (error: unknown) {
        setFeedback({
          tone: "error",
          text: errorText(error, t("applications.arch.errors.search")),
        });
      } finally {
        setSearching(false);
      }
    },
    [errorText, query, t],
  );

  const handleInstall = useCallback(
    async (pkg: PackageSearchResult) => {
      if (!allowed) {
        setFeedback({ tone: "error", text: t("common.systemChangesDisabled") });
        return;
      }

      setInstalling(pkg.name);
      setFeedback(null);
      try {
        await installPackage(pkg.name, pkg.origin);
        setResults((current) =>
          current?.filter((item) => item.name !== pkg.name) ?? current,
        );
        setFeedback({
          tone: "success",
          text: t("applications.arch.installed", { name: pkg.name }),
        });
        await onChanged();
      } catch (error: unknown) {
        setFeedback({
          tone: "error",
          text: errorText(error, t("applications.arch.errors.install")),
        });
      } finally {
        setInstalling(null);
      }
    },
    [allowed, errorText, onChanged, t],
  );

  const handleUpdate = useCallback(async () => {
    setUpdating(true);
    setFeedback(null);
    try {
      await updateAllPackages();
      setFeedback({ tone: "success", text: t("applications.arch.updateDone") });
      await onChanged();
    } catch (error: unknown) {
      setFeedback({
        tone: "error",
        text: errorText(error, t("applications.arch.errors.update")),
      });
    } finally {
      setUpdating(false);
    }
  }, [errorText, onChanged, t]);

  const handleClean = useCallback(async () => {
    setCleaning(true);
    setFeedback(null);
    try {
      const removed = await cleanPackages();
      setFeedback({
        tone: "success",
        text:
          removed.length === 0
            ? t("applications.arch.nothingToClean")
            : t("applications.arch.cleanDone", { count: removed.length }),
      });
      if (removed.length > 0) {
        await onChanged();
      }
    } catch (error: unknown) {
      setFeedback({
        tone: "error",
        text: errorText(error, t("applications.arch.errors.clean")),
      });
    } finally {
      setCleaning(false);
    }
  }, [errorText, onChanged, t]);

  if (!info || !info.arch || info.manager !== "pacman") return null;

  const managerLabel = info.manager === "pacman" ? "Pacman" : info.manager;
  const hint = info.aur
    ? t("applications.arch.hint", { manager: managerLabel })
    : t("applications.arch.hintNoAur", { manager: managerLabel });

  return (
    <Card
      title={t("applications.arch.title")}
      hint={hint}
      action={
        <div className="row gap">
          <ConfirmButton
            label={t("applications.arch.updateAll")}
            onConfirm={handleUpdate}
            busy={updating}
            disabled={!allowed || busy}
            icon={RefreshCw}
          />
          <ConfirmButton
            label={t("applications.arch.clean")}
            onConfirm={handleClean}
            busy={cleaning}
            disabled={!allowed || busy}
            icon={Trash2}
          />
        </div>
      }
    >
      <form
        className="proc-search"
        onSubmit={handleSearch}
        style={{ marginBottom: "0.75rem" }}
      >
        <Search size={15} strokeWidth={1.75} />
        <input
          type="text"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("applications.arch.searchPlaceholder")}
          aria-label={t("applications.arch.searchPlaceholder")}
          disabled={busy}
        />
        {query && (
          <button
            type="button"
            className="proc-search-clear"
            onClick={() => {
              setQuery("");
              setResults(null);
              setFeedback(null);
            }}
            title={t("applications.search.clear")}
            aria-label={t("applications.search.clear")}
            disabled={busy}
          >
            <X size={14} />
          </button>
        )}
        <Button
          type="submit"
          busy={searching}
          disabled={busy || query.trim() === ""}
        >
          {t("applications.arch.searchAction")}
        </Button>
      </form>

      {feedback && <Notice>{feedback.text}</Notice>}

      {searching ? (
        <Loading text={t("applications.arch.searching")} />
      ) : results === null ? (
        <p className="muted small">{t("applications.arch.searchHint")}</p>
      ) : results.length === 0 ? (
        <div className="empty">
          <p>{t("applications.arch.empty")}</p>
        </div>
      ) : (
        <ul className="list">
          {results.map((pkg) => (
            <li key={`${pkg.repository}/${pkg.name}`}>
              <div className="list-row static">
                <span className="grow">
                  <span className="ellipsis">{pkg.name}</span>
                  <span className="muted small ellipsis">{pkg.description}</span>
                </span>
                <span className="nowrap">{pkg.version}</span>
                <div className="row gap">
                  {pkg.origin === "aur" ? (
                    <span className="chip">{t("applications.arch.aur")}</span>
                  ) : (
                    <span
                      className="muted small nowrap"
                      title={t("applications.arch.official")}
                    >
                      {pkg.repository}
                    </span>
                  )}
                  <Button
                    variant="ghost"
                    icon={Download}
                    busy={installing === pkg.name}
                    disabled={!allowed || busy}
                    onClick={() => void handleInstall(pkg)}
                  >
                    {t("applications.arch.install")}
                  </Button>
                </div>
              </div>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
