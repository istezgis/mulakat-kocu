import { useState } from "react";
import { useTexts } from "../i18n";
import type { PartProps } from "./ChoiceQuestion";
import { Submit } from "./Submit";

/** Sıralama sorusu. Adımlar doğru sırayla seçilir; seçilen her adım sıra numarası alır. */
export function OrderQuestion({ question, feedback, active, onSubmit }: PartProps) {
  const t = useTexts();
  const [order, setOrder] = useState<string[]>([]);

  const toggle = (step: string) =>
    setOrder((now) => (now.includes(step) ? now.filter((other) => other !== step) : [...now, step]));

  if (feedback) {
    return (
      <>
        <h3>{t.quiz.rightOrder}</h3>
        <ol className="steps">
          {feedback.steps.map((step, index) => (
            <li key={step} className={order[index] === step ? "right" : "wrong"}>
              <span>
                {step}
                {order[index] !== step && <span className="muted">. {t.quiz.yourPlace(order.indexOf(step) + 1)}</span>}
              </span>
            </li>
          ))}
        </ol>
      </>
    );
  }

  return (
    <>
      <p className="muted">{t.quiz.orderHint}</p>
      <ul className="options">
        {question.options.map((step) => {
          const place = order.indexOf(step);
          return (
            <li key={step}>
              <button aria-pressed={place >= 0} onClick={() => toggle(step)}>
                <span className="key">{place >= 0 ? place + 1 : ""}</span>
                <span className="option-text">{step}</span>
              </button>
            </li>
          );
        })}
      </ul>
      <Submit
        active={active}
        keys={t.quiz.submitKeys}
        ready={order.length === question.options.length}
        onAnswer={(confident) => void onSubmit({ kind: "order", steps: order }, confident)}
      />
    </>
  );
}
