import { useTexts } from "../i18n";
import { useQuestionKeys } from "./keys";

type Props = { ready: boolean; active: boolean; keys: string; onAnswer: (confident: boolean) => void };

/** "Eminim" ve "Tahmin" düğmeleri ile Enter ve T kısayolları. */
export function Submit({ ready, active, keys, onAnswer }: Props) {
  const t = useTexts();
  useQuestionKeys(active && ready, (key, event) => {
    if (key !== "ENTER" && key !== "T") return;
    // Odaktaki şık düğmesine ayrıca basılmasın.
    event.preventDefault();
    onAnswer(key === "ENTER");
  });

  return (
    <div className="row submit">
      <button className="primary" disabled={!ready} onClick={() => onAnswer(true)}>
        {t.quiz.sure}
      </button>
      <button className="secondary" disabled={!ready} onClick={() => onAnswer(false)}>
        {t.quiz.guess}
      </button>
      <p className="muted keys">{keys}</p>
    </div>
  );
}
