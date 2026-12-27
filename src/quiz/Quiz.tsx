/**
 * Bir turu yönetir: soru göster, yanıtı gönder, geri bildirimi aç, sonrakine geç.
 * Turun sonunda özet gelir.
 */
import { useState } from "react";
import { type Answer, api, type Failure, type Feedback, type Question, toFailure } from "../api";
import { useTexts } from "../i18n";
import { ErrorNote } from "../ui";
import { Explanation } from "./Explanation";
import { ChoiceQuestion } from "./ChoiceQuestion";
import { OrderQuestion } from "./OrderQuestion";
import { RecallQuestion } from "./RecallQuestion";
import { Summary } from "./Summary";

export type Result = { question: Question; feedback: Feedback };

type Props = { questions: Question[]; mentorOn: boolean; onAgain: () => void; onLeave: () => void };

export function Quiz({ questions, mentorOn, onAgain, onLeave }: Props) {
  const t = useTexts();
  const [index, setIndex] = useState(0);
  const [results, setResults] = useState<Result[]>([]);
  const [feedback, setFeedback] = useState<Feedback>();
  const [failure, setFailure] = useState<Failure>();
  const [sending, setSending] = useState(false);

  const question = questions[index];
  if (!question) {
    return questions.length === 0 ? (
      <div className="quiz">
        <p>{t.quiz.empty}</p>
        <button className="secondary" onClick={onLeave}>
          {t.quiz.leave}
        </button>
      </div>
    ) : (
      <Summary results={results} onAgain={onAgain} onLeave={onLeave} />
    );
  }

  const submit = async (answer: Answer, confident: boolean) => {
    if (sending || feedback) return;
    setSending(true);
    setFailure(undefined);
    try {
      const result = await api.answer(question.id, answer, confident);
      setFeedback(result);
      setResults([...results, { question, feedback: result }]);
    } catch (error) {
      setFailure(toFailure(error));
    } finally {
      setSending(false);
    }
  };

  const next = () => {
    setFeedback(undefined);
    setIndex(index + 1);
    window.scrollTo(0, 0);
  };

  const parts = { question, feedback, onSubmit: submit };
  return (
    <div className="quiz">
      <header className="quiz-top">
        <ol className="progress" aria-label={t.quiz.progress(index + 1, questions.length)}>
          {questions.map((item, i) => (
            <li key={item.id} className={mark(results[i], i === index)} />
          ))}
        </ol>
        <button className="quiet" onClick={onLeave}>
          {t.quiz.leave}
        </button>
      </header>

      <main key={question.id}>
        <p className="muted">
          {question.topic}. {t.quiz.reason[question.reason]}
          {question.author && `, ${t.quiz.by(question.author)}`}
        </p>
        <h1 className="question">{question.q}</h1>
        {question.code && <pre>{question.code}</pre>}
        {question.kind === "choice" && <ChoiceQuestion {...parts} />}
        {question.kind === "order" && <OrderQuestion {...parts} />}
        {question.kind === "recall" && <RecallQuestion {...parts} />}
        {failure && <ErrorNote failure={failure} />}
        {feedback && (
          <Explanation
            question={question}
            feedback={feedback}
            mentorOn={mentorOn}
            last={index === questions.length - 1}
            onNext={next}
            onRemoved={() => setResults(results.filter((result) => result.question.id !== question.id))}
          />
        )}
      </main>
    </div>
  );
}

function mark(result: Result | undefined, current: boolean): string | undefined {
  if (result) return result.feedback.correct ? "right" : "wrong";
  return current ? "current" : undefined;
}
