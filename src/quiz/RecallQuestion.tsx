import { useState } from "react";
import { useTexts } from "../i18n";
import type { PartProps } from "./ChoiceQuestion";

/**
 * Açık uçlu soru. Önce kendi cevabını kurarsın, sonra beklenen noktalarla karşılaştırırsın.
 * Yazılan metin hiçbir yere kaydedilmez ya da gönderilmez; yalnızca düşünmeye yarar.
 */
export function RecallQuestion({ question, feedback, why, onSubmit }: PartProps) {
  const t = useTexts();
  const [shown, setShown] = useState(false);
  const [covered, setCovered] = useState<string[]>([]);

  const toggle = (point: string) =>
    setCovered((now) => (now.includes(point) ? now.filter((other) => other !== point) : [...now, point]));

  return (
    <>
      <p className="muted">{t.quiz.recallHint}</p>
      <textarea aria-label={t.quiz.recallLabel} rows={4} readOnly={shown} />
      {!shown ? (
        <div className="row submit">
          <button className="primary" onClick={() => setShown(true)}>
            {t.quiz.recallShow}
          </button>
          {why && <p className="muted">{why}</p>}
        </div>
      ) : (
        <>
          <fieldset className="points" disabled={!!feedback}>
            <legend>{t.quiz.recallCheck}</legend>
            {question.options.map((point) => (
              <label key={point} className="check">
                <input type="checkbox" checked={covered.includes(point)} onChange={() => toggle(point)} />
                <span>{point}</span>
              </label>
            ))}
          </fieldset>
          {!feedback && (
            <button
              className="primary"
              onClick={() => void onSubmit({ kind: "recall", covered: covered.length }, true)}
            >
              {t.quiz.recallSave}
            </button>
          )}
        </>
      )}
    </>
  );
}
