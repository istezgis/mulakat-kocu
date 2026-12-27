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

/** 1-9 tuşlarıyla seçim. `count` seçenek sayısıdır; `active` değilse tuşlar dinlenmez. */
export function useNumberKeys(count: number, active: boolean, onPick: (index: number) => void) {
  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      const number = Number(event.key);
      if (Number.isInteger(number) && number >= 1 && number <= count) onPick(number - 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [count, active, onPick]);
}
