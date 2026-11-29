import { useEffect, useMemo, useState } from "react";
import { Button, Search, X } from "@/core/ui";
import { getThirdPartyLicenses } from "../api";

interface Props {
  title: string;
  hint: string;
  searchPlaceholder: string;
  loadingText: string;
  errorText: string;
  noResultText: string;
  resultsText: string;
  closeText: string;
  onClose: () => void;
}

function format(template: string, values: Record<string, string | number>) {
  return template.replace(/\{\{(\w+)\}\}/g, (_, key: string) => String(values[key] ?? ""));
}

/** Panneau de lecture seule des licences embarquées dans l'application. */
export function ThirdPartyLicensesDialog({
  title,
  hint,
  searchPlaceholder,
  loadingText,
  errorText,
  noResultText,
  resultsText,
  closeText,
  onClose,
}: Props) {
  const [text, setText] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const [query, setQuery] = useState("");

  useEffect(() => {
    let alive = true;
    void getThirdPartyLicenses()
      .then((value) => {
        if (alive) setText(value);
      })
      .catch(() => {
        if (alive) setFailed(true);
      });
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const blocks = useMemo(() => text?.split(/(?=^### )/m) ?? [], [text]);
  const normalized = query.trim().toLowerCase();
  const visible = useMemo(
    () => (normalized ? blocks.filter((block) => block.toLowerCase().includes(normalized)) : blocks),
    [blocks, normalized],
  );

  return (
    <div className="modal-overlay" onClick={onClose}>
      <div
        className="modal about-licenses-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="about-licenses-title"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="modal-header">
          <div>
            <h2 id="about-licenses-title">{title}</h2>
            <p className="muted small">{hint}</p>
          </div>
          <Button variant="ghost" icon={X} onClick={onClose} aria-label={closeText} title={closeText} />
        </header>

        <div className="modal-content">
          {text === null && !failed && <p className="muted small">{loadingText}</p>}
          {failed && <p className="error small">{errorText}</p>}

          {text !== null && (
            <>
              <div className="search-container about-licenses-search">
                <Search size={17} className="search-icon" />
                <input
                  className="search-input"
                  type="search"
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  placeholder={searchPlaceholder}
                  aria-label={searchPlaceholder}
                />
              </div>
              <p className="muted small about-licenses-count">
                {format(resultsText, { count: visible.length, total: blocks.length })}
              </p>
              {visible.length === 0 ? (
                <p className="muted small">{noResultText}</p>
              ) : (
                <pre className="desktop-pre about-licenses" tabIndex={0}>
                  {visible.join("")}
                </pre>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
