import { useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { CheckCircle2, CircleAlert, Info, Loader2, Minus, Plus, TriangleAlert, X } from "./icons";
import type { AppIcon } from "./icons";

export {
  Activity,
  ArrowLeft,
  ArrowLeftRight,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  ChevronUp,
  CircleAlert,
  Cpu,
  Copy,
  Diff,
  Download,
  ExternalLink,
  FileCode,
  FileText,
  Folder,
  FolderOpen,
  FolderTree,
  Grid3X3,
  GripVertical,
  HardDrive,
  Home,
  Info,
  Loader2,
  Lock,
  Mail,
  MemoryStick,
  Minus,
  Monitor,
  Package,
  PackageCheck,
  Palette,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Power,
  PowerOff,
  RefreshCw,
  RotateCcw,
  RotateCw,
  Save,
  Search,
  Settings,
  ShieldCheck,
  Sparkles,
  Square,
  SquarePlay,
  Star,
  Stethoscope,
  Trash2,
  TriangleAlert,
  X,
} from "./icons";
export type { AppIcon, AppIconProps } from "./icons";

export function Card({ title, hint, action, children }: { title?: string; hint?: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="card">
      {(title || action) && (
        <header className="card-head">
          <div>
            {title && <h2>{title}</h2>}
            {hint && <p className="muted small">{hint}</p>}
          </div>
          {action}
        </header>
      )}
      {children}
    </section>
  );
}

interface BtnProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon?: AppIcon;
  busy?: boolean;
  variant?: "solid" | "ghost";
}

export function Button({ icon: Icon, busy, variant = "solid", children, ...rest }: BtnProps) {
  return (
    <button {...rest} disabled={rest.disabled || busy} className={`btn ${variant} ${rest.className ?? ""}`}>
      {busy ? <Loader2 size={16} className="spin" /> : Icon ? <Icon size={16} strokeWidth={1.75} /> : null}
      {children}
    </button>
  );
}

interface NumberStepperProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  ariaLabel?: string;
}

/**
 * Champ numérique avec boutons − / +. Le spinner natif est masqué en CSS car
 * il ne suit pas le thème sombre.
 */
export function NumberStepper({ value, min, max, step = 1, onChange, ariaLabel }: NumberStepperProps) {
  const { t } = useTranslation();
  const clamp = (next: number) => Math.min(max, Math.max(min, next));
  const adjust = (delta: number) => onChange(clamp(value + delta));

  return (
    <div className="number-stepper">
      <button
        type="button"
        className="number-stepper-btn"
        onClick={() => adjust(-step)}
        disabled={value <= min}
        aria-label={t("common.decrease")}
        title={t("common.decrease")}
      >
        <Minus size={14} strokeWidth={2} />
      </button>
      <input
        type="number"
        className="number-input"
        min={min}
        max={max}
        step={step}
        value={value}
        aria-label={ariaLabel}
        onChange={(event) => {
          const next = Number(event.target.value);
          if (Number.isFinite(next)) onChange(clamp(next));
        }}
      />
      <button
        type="button"
        className="number-stepper-btn"
        onClick={() => adjust(step)}
        disabled={value >= max}
        aria-label={t("common.increase")}
        title={t("common.increase")}
      >
        <Plus size={14} strokeWidth={2} />
      </button>
    </div>
  );
}

export type NotificationTone = "info" | "success" | "warning" | "error";

export interface NotificationAction {
  label: string;
  onClick: () => void;
}

export interface NotificationProps {
  tone: NotificationTone;
  title: string;
  message?: string;
  action?: NotificationAction;
  icon?: AppIcon;
  busy?: boolean;
  onClose?: () => void;
}

const NOTIFICATION_ICONS: Record<NotificationTone, AppIcon> = {
  info: Info,
  success: CheckCircle2,
  warning: TriangleAlert,
  error: CircleAlert,
};

/** Bulle de notification : bordure colorée permanente et un coin carré. */
export function Notification({ tone, title, message, action, icon, busy, onClose }: NotificationProps) {
  const { t } = useTranslation();
  const Icon = icon ?? NOTIFICATION_ICONS[tone];

  return (
    <div className={`notification ${tone}`} role="status">
      {busy ? (
        <Loader2 className="notification-icon spin" size={18} strokeWidth={1.75} />
      ) : (
        <Icon className="notification-icon" size={18} strokeWidth={1.75} />
      )}
      <div className="notification-body">
        <strong className="notification-title">{title}</strong>
        {message && <span className="notification-message">{message}</span>}
        {action && (
          <button type="button" className="notification-action" onClick={action.onClick}>
            {action.label}
          </button>
        )}
      </div>
      {onClose && (
        <button
          type="button"
          className="notification-close"
          onClick={onClose}
          aria-label={t("common.close")}
          title={t("common.close")}
        >
          <X size={14} strokeWidth={1.75} />
        </button>
      )}
    </div>
  );
}

/** Bouton en deux temps : évite les suppressions accidentelles sans fenêtre pop-up. */
export function ConfirmButton({ label, confirmLabel, onConfirm, busy, disabled, icon, iconOnly }: {
  label: string;
  confirmLabel?: string;
  onConfirm: () => void;
  busy?: boolean;
  disabled?: boolean;
  icon?: AppIcon;
  iconOnly?: boolean;
}) {
  const { t } = useTranslation();
  const [armed, setArmed] = useState(false);
  if (!armed) {
    return (
      <Button
        icon={icon}
        variant={iconOnly ? "ghost" : "solid"}
        className={iconOnly ? "icon-btn" : undefined}
        disabled={disabled}
        busy={busy}
        aria-label={iconOnly ? label : undefined}
        title={iconOnly ? label : undefined}
        onClick={() => setArmed(true)}
      >
        {iconOnly ? null : label}
      </Button>
    );
  }
  return (
    <span className="row gap">
      <Button disabled={disabled} busy={busy} onClick={() => { setArmed(false); onConfirm(); }}>{confirmLabel ?? t("common.confirm")}</Button>
      <Button variant="ghost" disabled={busy} onClick={() => setArmed(false)}>{t("common.cancel")}</Button>
    </span>
  );
}

export function Meter({ value, tone }: { value: number; tone?: "warn" | "danger" }) {
  return (
    <div className={`meter${tone ? ` ${tone}` : ""}`}>
      <div style={{ width: `${Math.min(100, Math.max(0, value))}%` }} />
    </div>
  );
}

export function Empty({ icon: Icon, text }: { icon: AppIcon; text: string }) {
  return (
    <div className="empty">
      <Icon size={22} strokeWidth={1.5} />
      <p>{text}</p>
    </div>
  );
}

export function Loading({ text }: { text?: string }) {
  const { t } = useTranslation();
  return (
    <div className="empty">
      <Loader2 size={20} className="spin" />
      <p>{text ?? t("common.loading")}</p>
    </div>
  );
}

export function PageHeader({ title, subtitle, action }: { title: string; subtitle: string; action?: ReactNode }) {
  return (
    <header className="page-head">
      <div>
        <h1>{title}</h1>
        <p className="muted">{subtitle}</p>
      </div>
      {action}
    </header>
  );
}

export function Notice({ children }: { children: ReactNode }) {
  return <div className="notice">{children}</div>;
}
