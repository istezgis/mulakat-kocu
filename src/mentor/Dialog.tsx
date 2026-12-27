import { useEffect, useRef } from "react";
import { useTexts } from "../i18n";

/** Sayfanın üstünde açılan pencere. Kapanınca odak, onu açan düğmeye döner. */
export function Dialog({ title, onClose, children }: { title: string; onClose: () => void; children: React.ReactNode }) {
  const t = useTexts();
  const dialog = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    const before = document.activeElement;
    // `showModal` arkadaki sayfayı klavyeye de kapatır. Olmayan eski motorda pencere yine görünür.
    if (typeof element.showModal === "function") element.showModal();
    else element.setAttribute("open", "");
    return () => {
      if (before instanceof HTMLElement) before.focus({ preventScroll: true });
    };
  }, []);

  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <header className="spread">
        <h2>{title}</h2>
        <button className="quiet" onClick={onClose}>
          {t.common.close}
        </button>
      </header>
      {children}
    </dialog>
  );
}
