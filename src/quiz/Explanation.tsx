import { useEffect, useRef, useState } from "react";
import { api, type Failure, type Feedback, type Question, toFailure, type Video } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useMentor } from "../mentor/MentorContext";
import { inline, Prose } from "../Prose";
import { ExternalLink, VideoLinks } from "../ui";
import { Clamp } from "./Clamp";
import { letter } from "./keys";

type Props = {
  question: Question;
  feedback: Feedback;
  /** Seçilen şık; sıralama ve açık uçlu soruda yoktur. */
  picked: string | undefined;
  last: boolean;
  onNext: () => void;
  onRemoved: () => void;
};

/**
 * Yanıttan sonra açılan öğretici bölüm. Her soruda aynı sıra: sonuç, diğer şıklar, mentorun notu,
 * kaynaklar, en altta düğmeler. Olmayan bölüm yazılmaz, kalanların yeri değişmez.
 */
export function Explanation({ question, feedback, picked, last, onNext, onRemoved }: Props) {
  const t = useTexts();
  const mentor = useMentor();
  const next = useRef<HTMLButtonElement>(null);
  const [removed, setRemoved] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const [asking, setAsking] = useState(false);

  // Odak "Sonraki"ye geçer: Enter ile devam edilir, sayfa ise yerinde kalır.
  useEffect(() => next.current?.focus({ preventScroll: true }), []);

  const { outcome } = feedback;
  const title =
    question.kind === "recall" && outcome !== "overconfident"
      ? t.quiz.recallOutcome[outcome]
      : t.quiz.outcome[outcome];

  const letterOf = (option: string) => letter(question.options.indexOf(option));
  // Kullanıcının düştüğü yanlış en üstte; ötekiler ekrandaki sırayla.
  const wrong = [...feedback.wrong].sort(
    (a, b) =>
      Number(b.t === picked) - Number(a.t === picked) || question.options.indexOf(a.t) - question.options.indexOf(b.t),
  );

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
      <section className="panel" role="status">
        <h2 className={feedback.correct ? undefined : "bad"}>{title}</h2>
        {question.kind === "choice" && feedback.answer !== null && (
          <p className="right-answer">
            {t.quiz.rightAnswer(letterOf(feedback.answer))} {feedback.answer}
          </p>
        )}
        <Prose text={feedback.explain} />
      </section>
      {wrong.length > 0 && (
        <section className="panel">
          <h3>{t.quiz.whyNot}</h3>
          <ul className="why-not">
            {wrong.map((option) => (
              <li key={option.t}>
                <span className="key">{letterOf(option.t)}</span>
                <div>
                  <div className="why-option">
                    <Clamp>{option.t}</Clamp>
                    {option.t === picked && <span className="bad">{t.quiz.yourPick}</span>}
                  </div>
                  <p>{inline(option.why)}</p>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
      <section className="panel mentor-note">
        <h3>{t.quiz.mentorSays}</h3>
        <Prose text={feedback.mentor} />
      </section>
      {(feedback.source || feedback.videos.length > 0) && (
        <section className="panel">
          <h3>{t.quiz.more}</h3>
          <ul className="videos">
            {feedback.source && (
              <li>
                <ExternalLink url={feedback.source}>{t.quiz.source}</ExternalLink>
              </li>
            )}
            <VideoLinks videos={feedback.videos} />
          </ul>
        </section>
      )}
      {asking && !removed && <AskMentor questionId={question.id} />}
      {removed && <p role="status">{t.quiz.removed}</p>}
      {failure && <ErrorNote failure={failure} onRetry={() => void remove()} />}
      <div className="next">
        <button ref={next} className="primary" onClick={onNext}>
          {last ? t.quiz.finish : t.quiz.next}
        </button>
        {!removed && (
          <>
            <span className="muted">{t.quiz.again(feedback.next_in_days)}</span>
            <span className="next-more">
              {/* Mentor yoksa önce bağlanma penceresi açılır, bağlanınca soru kutusu gelir. */}
              {!asking && mentor.statuses && (
                <button className="quiet" onClick={() => mentor.withMentor(() => setAsking(true))}>
                  {t.quiz.ask}
                </button>
              )}
              {question.author && (
                <button className="quiet" onClick={() => void remove()}>
                  {t.quiz.remove}
                </button>
              )}
            </span>
          </>
        )}
      </div>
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
        <div key={index} className="panel turn">
          <p className="asked">{turn.asked}</p>
          <Prose text={turn.answer} />
          {turn.video && (
            <ul className="videos">
              <VideoLinks videos={[turn.video]} />
            </ul>
          )}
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
          autoFocus
          aria-label={t.quiz.ask}
          placeholder={t.quiz.askPlaceholder}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
        <button className="secondary" disabled={thinking || text.trim() === ""}>
          {thinking ? t.quiz.asking : t.quiz.send}
        </button>
      </form>
      {failure && <ErrorNote failure={failure} onRetry={() => void ask()} />}
    </div>
  );
}
