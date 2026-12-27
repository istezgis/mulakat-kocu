import { useEffect, useRef, useState } from "react";
import { api, type Failure, type Feedback, type Question, toFailure, type Video } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { ExternalLink, VideoList } from "../ui";

type Props = {
  question: Question;
  feedback: Feedback;
  last: boolean;
  onNext: () => void;
  onRemoved: () => void;
};

/** Yanıttan sonra açılan öğretici bölüm: sonuç, gerekçe, mentorun notu, video ve "Mentora sor". */
export function Explanation({ question, feedback, last, onNext, onRemoved }: Props) {
  const t = useTexts();
  const mentor = useMentor();
  const next = useRef<HTMLButtonElement>(null);
  const [removed, setRemoved] = useState(false);
  const [failure, setFailure] = useState<Failure>();

  // Odak "Sonraki"ye geçer: Enter ile devam edilir, sayfa ise yerinde kalır.
  useEffect(() => next.current?.focus({ preventScroll: true }), []);

  const { outcome } = feedback;
  const title =
    question.kind === "recall" && outcome !== "overconfident"
      ? t.quiz.recallOutcome[outcome]
      : t.quiz.outcome[outcome];

  const remove = async () => {
    try {
      await api.removeQuestion(question.id);
      setRemoved(true);
      onRemoved();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };

  return (
    <section className="explanation">
      <div role="status">
        <h2 className={feedback.correct ? undefined : "bad"}>{title}</h2>
        <p>{feedback.explain}</p>
      </div>
      {feedback.wrong.length > 0 && (
        <section>
          <h3>{t.quiz.whyNot}</h3>
          <ul className="why-not">
            {feedback.wrong.map((option) => (
              <li key={option.t}>
                <strong>{option.t}</strong>
                {option.why}
              </li>
            ))}
          </ul>
        </section>
      )}
      <aside className="mentor-note">
        <h3>{t.quiz.mentorSays}</h3>
        <p>{feedback.mentor}</p>
      </aside>
      <VideoList videos={feedback.videos} />
      {feedback.source && (
        <p>
          <ExternalLink url={feedback.source}>{t.quiz.source}</ExternalLink>
        </p>
      )}
      <div className="row next">
        <button ref={next} className="primary" onClick={onNext}>
          {last ? t.quiz.finish : t.quiz.next}
        </button>
        {!removed && <span className="muted">{t.quiz.again(feedback.next_in_days)}</span>}
      </div>
      {!removed &&
        (mentor.connected ? (
          <AskMentor questionId={question.id} />
        ) : (
          mentor.statuses && (
            <p className="muted">
              {t.quiz.askOffline}{" "}
              <button className="quiet" onClick={() => mentor.open()}>
                {t.mentor.connectAny}
              </button>
            </p>
          )
        ))}
      {question.author &&
        (removed ? (
          <p role="status">{t.quiz.removed}</p>
        ) : (
          <button className="quiet" onClick={() => void remove()}>
            {t.quiz.remove}
          </button>
        ))}
      {failure && <ErrorNote failure={failure} onRetry={() => void remove()} />}
    </section>
  );
}

type Turn = { asked: string; author: string; answer: string; video: Video | null };

function AskMentor({ questionId }: { questionId: string }) {
  const t = useTexts();
  const [turns, setTurns] = useState<Turn[]>([]);
  const [text, setText] = useState("");
  const [thinking, setThinking] = useState(false);
  const [failure, setFailure] = useState<Failure>();

  const ask = async () => {
    const asked = text.trim();
    if (!asked || thinking) return;
    setThinking(true);
    setFailure(undefined);
    try {
      const reply = await api.askMentor(questionId, asked);
      setTurns((now) => [...now, { asked, ...reply }]);
      setText("");
    } catch (error) {
      setFailure(toFailure(error));
    } finally {
      setThinking(false);
    }
  };

  return (
    <div className="ask">
      {turns.map((turn, index) => (
        <div key={index}>
          <p className="asked">{turn.asked}</p>
          <p className="mentor-text">{turn.answer}</p>
          {turn.video && <VideoList videos={[turn.video]} />}
        </div>
      ))}
      <form
        className="joined"
        onSubmit={(event) => {
          event.preventDefault();
          void ask();
        }}
      >
        <input
          type="text"
          aria-label={t.quiz.ask}
          placeholder={t.quiz.askPlaceholder}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
        <button className="secondary" disabled={thinking || text.trim() === ""}>
          {thinking ? t.quiz.asking : t.quiz.ask}
        </button>
      </form>
      {failure && <ErrorNote failure={failure} onRetry={() => void ask()} />}
    </div>
  );
}
