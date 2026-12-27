import { useEffect } from "react";
import { useTexts } from "../i18n";

type Props = { ready: boolean; keys: string; onAnswer: (confident: boolean) => void };

/** "Eminim" ve "Tahmin" düğmeleri ile Enter ve T kısayolları. */
export function Submit({ ready, keys, onAnswer }: Props) {
  const t = useTexts();

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!ready || event.repeat || event.metaKey || event.ctrlKey || event.altKey) return;
      // Odak bu iki düğmeden birindeyse Enter zaten o düğmeye basar.
      if (event.target instanceof HTMLElement && event.target.closest(".submit")) return;
      const key = event.key.toLowerCase();
      if (key !== "enter" && key !== "t") return;
      event.preventDefault();
      onAnswer(key === "enter");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [ready, onAnswer]);

  return (
    <>
      <div className="row submit">
        <button className="primary" disabled={!ready} onClick={() => onAnswer(true)}>
          {t.quiz.sure}
        </button>
        <button className="guess" disabled={!ready} onClick={() => onAnswer(false)}>
          {t.quiz.guess}
        </button>
      </div>
      <p className="muted keys">{keys}</p>
    </>
  );
}

/** Şıkların harfi. Rakam olsaydı "3" yazan şıkkın önünde "1" dururdu. */
export const letter = (index: number) => String.fromCharCode(65 + index);

/** A-D ya da 1-4 tuşlarıyla seçim. `active` değilse tuşlar dinlenmez. */
export function useOptionKeys(count: number, active: boolean, onPick: (index: number) => void) {
  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      const key = event.key.toUpperCase();
      for (let index = 0; index < count; index++) {
        if (key === letter(index) || key === String(index + 1)) onPick(index);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [count, active, onPick]);
}
