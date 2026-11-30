import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { Notification, type NotificationAction, type NotificationTone } from "@/core/ui";

export interface NotificationInput {
  tone: NotificationTone;
  title: string;
  message?: string;
  action?: NotificationAction;
  busy?: boolean;
  dismissible?: boolean;
}

export interface AppNotification extends NotificationInput {
  id: string;
}

interface NotificationContextValue {
  notify: (input: NotificationInput) => string;
  update: (id: string, patch: Partial<NotificationInput>) => void;
  dismiss: (id: string) => void;
}

const NotificationContext = createContext<NotificationContextValue | null>(null);

/** Pile de notifications persistantes, affichée en bas à droite de la fenêtre. */
export function NotificationProvider({ children }: { children: ReactNode }) {
  const [notifications, setNotifications] = useState<AppNotification[]>([]);
  const nextId = useRef(1);

  const notify = useCallback((input: NotificationInput) => {
    const id = `notification-${nextId.current++}`;
    setNotifications((current) => [...current, { ...input, id }]);
    return id;
  }, []);

  const update = useCallback((id: string, patch: Partial<NotificationInput>) => {
    setNotifications((current) =>
      current.map((notification) =>
        notification.id === id ? { ...notification, ...patch } : notification,
      ),
    );
  }, []);

  const dismiss = useCallback((id: string) => {
    setNotifications((current) => current.filter((notification) => notification.id !== id));
  }, []);

  const value = useMemo(() => ({ notify, update, dismiss }), [notify, update, dismiss]);

  return (
    <NotificationContext.Provider value={value}>
      {children}
      <div className="notification-stack" role="region" aria-live="polite">
        {notifications.map(({ id, dismissible, ...notification }) => (
          <Notification
            key={id}
            {...notification}
            onClose={dismissible === false ? undefined : () => dismiss(id)}
          />
        ))}
      </div>
    </NotificationContext.Provider>
  );
}

export function useNotifications(): NotificationContextValue {
  const context = useContext(NotificationContext);
  if (!context) throw new Error("useNotifications must be used within NotificationProvider");
  return context;
}
