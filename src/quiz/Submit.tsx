import { useTexts } from "../i18n";
import { useQuestionKeys } from "./keys";

type Props = {
  ready: boolean;
  active: boolean;
  why: string | undefined;
  onAnswer: (confident: boolean) => void;
};

/** "Eminim" ve "Tahmin ediyorum" düğmeleri, Enter ve T kısayolları, yanında sorunun neden geldiği. */
export function Submit({ ready, active, why, onAnswer }: Props) {
  const t = useTexts();
  useQuestionKeys(active && ready, (key, event) => {
    if (key !== "ENTER" && key !== "T") return;
    // Odaktaki şık düğmesine ayrıca basılmasın.
    event.preventDefault();
    onAnswer(key === "ENTER");
  });

  return (
    <div className="row submit">
      <button
        className="primary"
        title={t.quiz.key("Enter")}
        aria-keyshortcuts="Enter"
        disabled={!ready}
        onClick={() => onAnswer(true)}
      >
        {t.quiz.sure}
      </button>
      <button
        className="secondary"
        title={t.quiz.key("T")}
        aria-keyshortcuts="T"
        disabled={!ready}
        onClick={() => onAnswer(false)}
      >
        {t.quiz.guess}
      </button>
      {why && <p className="muted">{why}</p>}
    </div>
  );
}
