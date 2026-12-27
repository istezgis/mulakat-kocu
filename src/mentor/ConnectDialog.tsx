import { useEffect, useRef } from "react";
import { useTexts } from "../i18n";
import { Connect } from "./Connect";
import { useMentor } from "./MentorContext";

/** Mentor gereken her yerden açılan pencere. Kapatmak süren bağlanmayı durdurmaz; kenar çubuğunda görünür. */
export function ConnectDialog() {
  const { isOpen } = useMentor();
  return isOpen ? <OpenDialog /> : null;
}

function OpenDialog() {
  const t = useTexts();
  const { close } = useMentor();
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
      aria-label={t.mentor.dialogTitle}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <header className="spread">
        <h2>{t.mentor.dialogTitle}</h2>
        <button className="quiet" onClick={close}>
          {t.common.close}
        </button>
      </header>
      <p className="muted">{t.mentor.dialogHint}</p>
      <Connect />
    </dialog>
  );
}
