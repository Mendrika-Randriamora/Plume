import { ExternalLink as OpenIcon, type AppIcon } from "@/core/ui";
import { openExternal } from "../openExternal";

interface Props {
  href: string;
  label: string;
  icon: AppIcon;
  onError: () => void;
}

/** Lien externe ouvert dans le navigateur du système, jamais dans la webview. */
export function ExternalLinkItem({ href, label, icon: Icon, onError }: Props) {
  return (
    <li>
      <button className="list-row" onClick={() => void openExternal(href).catch(onError)} title={href}>
        <Icon size={18} strokeWidth={1.75} />
        <span className="grow">{label}</span>
        <span className="muted small about-link-hint">{href}</span>
        <OpenIcon size={15} strokeWidth={1.75} className="muted" />
      </button>
    </li>
  );
}
