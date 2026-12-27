/**
 * Masadaki turu yönetir: soru göster, yanıtı gönder, geri bildirimi aç, sonrakine geç.
 * Turun sonunda aynı yerde özet gelir.
 */
import { useState } from "react";
import { type Answer, api, type Failure, type Feedback, type Question, toFailure, type Topic } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { TopicName } from "../ui";
import { ChoiceQuestion } from "./ChoiceQuestion";
import { Explanation } from "./Explanation";
import { OrderQuestion } from "./OrderQuestion";
import { RecallQuestion } from "./RecallQuestion";
import { Summary } from "./Summary";

export type Result = { question: Question; feedback: Feedback };

type Props = {
  questions: Question[];
  topics: Topic[];
  /** Egzersiz turuysa kimliği; yanıtlar o egzersizin sonucuna da yazılır. */
  exercise: number | null;
  active: boolean;
  /** Kullanıcı tura dokundu: üstüne kendiliğinden başka tur açılmamalı. */
  onTouch: () => void;
  onAnswered: () => void;
  onAgain: () => void;
};

export function Quiz({ questions, topics, exercise, active, onTouch, onAnswered, onAgain }: Props) {
  const t = useTexts();
  const [index, setIndex] = useState(0);
  const [results, setResults] = useState<Result[]>([]);
  const [feedback, setFeedback] = useState<Feedback>();
  const [failure, setFailure] = useState<Failure>();
  const [sending, setSending] = useState(false);

  const question = questions[index];
  if (!question) {
    if (questions.length === 0) return <p>{t.quiz.empty}</p>;
    return <Summary results={results} onAgain={onAgain} />;
  }

  const submit = async (answer: Answer, confident: boolean) => {
    if (sending || feedback) return;
    onTouch();
    setSending(true);
    setFailure(undefined);
    try {
      const result = await api.answer(question.id, answer, confident, exercise);
      setFeedback(result);
      setResults((now) => [...now, { question, feedback: result }]);
      onAnswered();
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

  const resultOf = (item: Question) => results.find((result) => result.question.id === item.id);
  // Sorunun `topic` alanı konunun adıdır; rengi bulmak için kimliğine çevrilir.
  const topicId = topics.find((topic) => topic.name === question.topic)?.id;
  const parts = { question, feedback, active, onSubmit: submit };
  return (
    <div className="quiz" onClickCapture={onTouch} onChangeCapture={onTouch}>
      <div className="quiz-top">
        <p className="origin">
          <TopicName id={topicId} name={question.topic} />
          <span className="muted">
            {t.quiz.reason[question.reason]}
            {question.author && `, ${t.quiz.by(question.author)}`}
          </span>
        </p>
        <div className="progress-line">
          <span className="muted">{t.quiz.progress(index + 1, questions.length)}</span>
          <ol className="progress" aria-hidden="true">
            {questions.map((item, i) => (
              <li key={item.id} className={mark(resultOf(item), i === index)} />
            ))}
          </ol>
        </div>
      </div>

      <div key={question.id} className="quiz-body">
        <h2 className="question">{question.q}</h2>
        {question.code && <pre tabIndex={0}>{question.code}</pre>}
        {question.kind === "choice" && <ChoiceQuestion {...parts} />}
        {question.kind === "order" && <OrderQuestion {...parts} />}
        {question.kind === "recall" && <RecallQuestion {...parts} />}
        {failure && <ErrorNote failure={failure} />}
        {feedback && (
          <Explanation
            question={question}
            feedback={feedback}
            last={index === questions.length - 1}
            onNext={next}
            onRemoved={() => {
              setResults((now) => now.filter((result) => result.question.id !== question.id));
              onAnswered();
            }}
          />
        )}
      </div>
    </div>
  );
}

function mark(result: Result | undefined, current: boolean): string | undefined {
  if (result) return result.feedback.correct ? "right" : "wrong";
  return current ? "current" : undefined;
}
