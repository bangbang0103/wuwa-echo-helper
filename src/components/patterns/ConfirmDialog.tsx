import React, { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { AlertTriangle } from "lucide-react";
import { Button } from "../primitives/Button";
import { Icon } from "../primitives/Icon";

export interface ConfirmDialogProps {
  title: string;
  description: string;
  items?: string[];
  confirmLabel: string;
  onConfirm: () => void;
  onClose: () => void;
}

/** 破坏性操作二次确认：失败态不会在点击后自动消失。 */
export const ConfirmDialog: React.FC<ConfirmDialogProps> = ({
  title,
  description,
  items = [],
  confirmLabel,
  onConfirm,
  onClose,
}) => {
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  const dialogRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const previousFocus = document.activeElement as HTMLElement | null;
    const timer = window.requestAnimationFrame(() => {
      dialogRef.current
        ?.querySelector<HTMLButtonElement>(
          ".confirm-dialog__actions .btn--secondary"
        )
        ?.focus();
    });
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        closeRef.current();
        return;
      }
      if (event.key !== "Tab") return;
      const dialog = dialogRef.current;
      if (!dialog) return;
      const focusable = Array.from(
        dialog.querySelectorAll<HTMLElement>(
          "button:not(:disabled), input:not(:disabled), [href], [tabindex]:not([tabindex='-1'])"
        )
      );
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && (document.activeElement === first || document.activeElement === dialog)) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", handleKey);
    return () => {
      window.cancelAnimationFrame(timer);
      document.removeEventListener("keydown", handleKey);
      previousFocus?.focus();
    };
  }, []);

  return createPortal(
    <div
      className="confirm-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        ref={dialogRef}
        className="confirm-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={title}
      >
        <div className="confirm-dialog__head">
          <span className="confirm-dialog__icon">
            <Icon as={AlertTriangle} size="lg" />
          </span>
          <h2 className="confirm-dialog__title">{title}</h2>
        </div>
        <p className="confirm-dialog__description">{description}</p>
        {items.length > 0 ? (
          <ul className="confirm-dialog__items">
            {items.slice(0, 5).map((item, index) => (
              <li key={`${index}-${item}`}>{item}</li>
            ))}
            {items.length > 5 ? <li>… 共 {items.length} 项</li> : null}
          </ul>
        ) : null}
        <div className="confirm-dialog__actions">
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button
            variant="danger"
            onClick={() => {
              onConfirm();
              onClose();
            }}
          >
            {confirmLabel}
          </Button>
        </div>
      </div>
    </div>,
    document.body
  );
};
