import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Button,
  Card,
  CircleAlert,
  FileCode,
  FileText,
  Mail,
  TriangleAlert,
} from "@/core/ui";
import { PlumeMark } from "@/core/layout/PlumeMark";
import { getCurrentVersion } from "@/core/updater";
import content from "./content.json";
import { getLocalPaths, type LocalPaths } from "./api";
import { openExternal } from "./openExternal";
import { ExternalLinkItem } from "./components/ExternalLinkItem";
import { ThirdPartyLicensesDialog } from "./components/ThirdPartyLicensesDialog";

function format(template: string, values: Record<string, string>) {
  return template.replace(/\{\{(\w+)\}\}/g, (_, key: string) => values[key] ?? "");
}

/** Les adresses à renseigner restent visibles dans l'interface au lieu de devenir des liens morts. */
const missing = (value: string) => value.includes("REMPLACER");

export function AboutPage() {
  const { i18n } = useTranslation();
  const text = content[i18n.resolvedLanguage === "en" ? "en" : "fr"];
  const links = content.links;

  const [version, setVersion] = useState<string | null>(null);
  const [paths, setPaths] = useState<LocalPaths | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);

  const onOpenError = useCallback(() => setError(text.openError), [text.openError]);

  useEffect(() => {
    void getCurrentVersion().then(setVersion);
    void getLocalPaths().then(setPaths).catch(() => setPaths(null));
  }, []);

  const openLink = (url: string) => void openExternal(url).catch(onOpenError);

  const values = {
    version: version ?? text.versionUnknown,
    publisher: content.publisher,
    organization: content.organization,
    year: content.year,
    configFile: paths?.configFile ?? "—",
    backupsDir: paths?.backupsDir ?? "—",
  };

  return (
    <>
      <Card>
        <div className="about-single">
          <section className="about-section about-hero-section">
            <div className="about-hero">
              <span className="about-hero-mark">
                <PlumeMark size={68} />
              </span>
              <div className="about-hero-details">
                <h3>Plume</h3>
                <p className="muted">{format(text.version, values)}</p>
                <p>{format(text.developedBy, values)}</p>
                <p className="muted small">{format(text.publishedBy, values)}</p>
              </div>
            </div>
            <p className="muted small about-spaced">{text.subtitle}</p>
          </section>

          <section className="about-section">
            <h3>{text.source.title}</h3>
            <p className="muted small">{text.source.hint}</p>
            <ul className="list">
              <ExternalLinkItem href={links.repository} label={text.source.repository} icon={FileCode} onError={onOpenError} />
              <ExternalLinkItem href={links.issues} label={text.source.issues} icon={CircleAlert} onError={onOpenError} />
              {missing(links.contactEmail) ? (
                <li className="list-row about-placeholder">
                  <Mail size={18} strokeWidth={1.75} />
                  <span className="grow">{text.source.email}</span>
                  <span className="small">{text.source.missing}</span>
                </li>
              ) : (
                <ExternalLinkItem
                  href={`mailto:${links.contactEmail}`}
                  label={text.source.email}
                  icon={Mail}
                  onError={onOpenError}
                />
              )}
            </ul>
          </section>

          <section className="about-section about-warning">
            <TriangleAlert size={20} strokeWidth={1.75} />
            <div>
              <h3>{text.warning.title}</h3>
              <p>{text.warning.text}</p>
            </div>
          </section>

          <section className="about-section">
            <h3>{text.privacy.title}</h3>
            <p>{text.privacy.text}</p>
            <p className="about-spaced">{text.privacy.localData}</p>
            <p className="about-path">
              {format(text.privacy.localFiles, values)}
            </p>
            <p className="muted small about-spaced">{text.privacy.elevation}</p>
          </section>

          <section className="about-section">
            <h3>{text.license.title}</h3>
            <p className="about-copyright">{format(text.license.copyright, values)}</p>
            <p className="about-spaced">{text.license.summary}</p>
            <p className="muted small about-spaced">{text.license.ownership}</p>
            <h4 className="about-subtitle">{text.license.fullTitle}</h4>
            <pre className="about-license">{content.mitLicense}</pre>
          </section>

          <section className="about-section">
            <h3>{text.trademarks.title}</h3>
            <p>{text.trademarks.text}</p>
          </section>

          <section className="about-section">
            <h3>{text.credits.title}</h3>
            <p>{text.credits.text}</p>
            <ul className="about-credits">
              {text.credits.items.map((item) => (
                <li key={item.label}>
                  {item.url ? (
                    <button className="repo-link" onClick={() => openLink(item.url)} title={item.url}>
                      {item.label}
                    </button>
                  ) : (
                    <span>{item.label}</span>
                  )}
                </li>
              ))}
            </ul>
            <p className="about-spaced">
              {text.credits.inspiration}{" "}
              <button className="repo-link" onClick={() => openLink(links.porter)} title={links.porter}>
                {text.credits.inspirationLink}
              </button>
            </p>
          </section>

          <section className="about-section">
            <h3>{text.thirdParty.title}</h3>
            <p className="muted small">{text.thirdParty.hint}</p>
            <div className="about-spaced">
              <Button icon={FileText} onClick={() => setDialogOpen(true)}>
                {text.thirdParty.button}
              </Button>
            </div>
          </section>

          <section className="about-section">
            <h3>{text.legal.title}</h3>
            <p className="muted small">{format(text.legal.updated, values)}</p>

            <h4 className="about-subtitle">{text.legal.termsTitle}</h4>
            <div className="about-legal">
              {text.legal.terms.map((paragraph) => (
                <p key={paragraph}>{format(paragraph, values)}</p>
              ))}
            </div>

            <h4 className="about-subtitle">{text.legal.privacyTitle}</h4>
            <div className="about-legal">
              {text.legal.privacy.map((paragraph) => (
                <p key={paragraph}>{format(paragraph, values)}</p>
              ))}
            </div>
          </section>

          {error && <p className="error small about-spaced">{error}</p>}
        </div>
      </Card>

      {dialogOpen && (
        <ThirdPartyLicensesDialog
          title={text.thirdParty.dialogTitle}
          hint={text.thirdParty.dialogHint}
          searchPlaceholder={text.thirdParty.searchPlaceholder}
          loadingText={text.thirdParty.loading}
          errorText={text.thirdParty.error}
          noResultText={text.thirdParty.noResult}
          resultsText={text.thirdParty.results}
          closeText={text.thirdParty.close}
          onClose={() => setDialogOpen(false)}
        />
      )}
    </>
  );
}
