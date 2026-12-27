import { useEffect } from "react";

/** Şıkların harfi. Rakam olsaydı "3" yazan şıkkın önünde "1" dururdu. */
export const letter = (index: number) => String.fromCharCode(65 + index);

/**
 * Tuş bu soruya mı ait? Sayfada başka düğmeler ve metin alanları da var: odak onlardan
 * birindeyse tuş onlarındır. Şık düğmeleri sorunun parçası olduğu için sayılmaz.
 */
function isForQuestion(event: KeyboardEvent): boolean {
  if (event.repeat || event.metaKey || event.ctrlKey || event.altKey) return false;
  if (document.querySelector("dialog[open]")) return false;
  const control =
    event.target instanceof Element &&
    event.target.closest("button, a, input, textarea, select, summary, [contenteditable]");
  return !control || control.closest(".options") !== null;
}

/** Tuşları sayfa genelinde dinler. `active` değilken (soru gizli ya da yanıtlanmış) dinlemez. */
export function useQuestionKeys(active: boolean, onKey: (key: string, event: KeyboardEvent) => void) {
  useEffect(() => {
    if (!active) return;
    const listen = (event: KeyboardEvent) => {
      if (isForQuestion(event)) onKey(event.key.toUpperCase(), event);
    };
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, [active, onKey]);
}
