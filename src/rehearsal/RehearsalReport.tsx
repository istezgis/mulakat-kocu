/** Biten provanın değerlendirmesi: önce özet, sonra soru soru. */
import { useState } from "react";
import { api, type Failure, type Rehearsal, type RehearsalReview, type Scope, toFailure, type Topic } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { type Film, Films } from "./Films";

type Props = {
  run: Rehearsal;
  report: NonNullable<Rehearsal["report"]>;
  topics: Topic[];
  films: Film[];
  onFilms: (films: Film[]) => void;
  onStep: (run: Rehearsal) => void;
  onStart: (scope: Scope, name?: string) => void;
  onLeave: () => void;
};

export function RehearsalReport({ run, report, topics, films, onFilms, onStep, onStart, onLeave }: Props) {
  const t = useTexts();
  const [failure, setFailure] = useState<Failure>();
  const points = report.reviews.reduce((sum, review) => sum + review.points, 0);
  const asked = [...new Set(run.replies.map((reply) => reply.question))];
  const repeat = async (question: number) => {
    setFailure(undefined);
    try {
      onStep(await api.repeatRehearsalQuestion(run.id, question));
    } catch (error) {
      setFailure(toFailure(error));
    }
  };

  return (
    <article className="column rehearsal">
      <header className="case-head">
        <h1>{[run.company, run.role].filter(Boolean).join(", ")}</h1>
        <p className="muted">{t.rehearsal.by(report.author, points, report.reviews.length * 4)}</p>
      </header>
      <p className="rehearsal-summary" lang={run.setup.lang}>
        {report.summary}
      </p>
      {failure && <ErrorNote failure={failure} />}
      <Films films={films} lang={run.setup.lang} onChange={onFilms} />
      {asked.map((question) => {
        const review = report.reviews.find((one) => one.question === question);
        const topic = run.topics[question];
        const name = topics.find((one) => one.id === topic)?.name;
        return (
          <section key={question} className="panel rehearsal-review">
            <Exchange run={run} question={question} points={review?.points} />
            {review && <Feedback review={review} run={run} />}
            {review && topic && name && (
              <div className="row">
                <button className="secondary small" onClick={() => onStart({ mode: "topics", ids: [topic] }, name)}>
                  {t.rehearsal.study}: {name}
                </button>
                {run.repeated.includes(question) ? (
                  <p className="muted" role="status">
                    {t.rehearsal.repeated}
                  </p>
                ) : (
                  review.points < 4 && (
                    <button className="secondary small" onClick={() => void repeat(question)}>
                      {t.rehearsal.repeat}
                    </button>
                  )
                )}
              </div>
            )}
          </section>
        );
      })}
      <button className="secondary" onClick={onLeave}>
        {t.rehearsal.leave}
      </button>
    </article>
  );
}

/** Soru, cevap ve varsa takip sorusuyla cevabı. */
function Exchange({ run, question, points }: { run: Rehearsal; question: number; points: number | undefined }) {
  const t = useTexts();
  const replies = run.replies.filter((reply) => reply.question === question);
  return replies.map((reply) => (
    <div key={reply.asked} className="exchange">
      <div className="spread">
        <h2 lang={run.setup.lang}>{reply.asked}</h2>
        {!reply.follow_up && points !== undefined && <span className="mark-points">{t.cases.points(points)}</span>}
      </div>
      {reply.text === "" ? (
        <p className="muted">{t.rehearsal.skipped}</p>
      ) : (
        <details>
          <summary>{t.rehearsal.you}</summary>
          <p className="prose" lang={run.setup.lang}>
            {reply.text}
          </p>
        </details>
      )}
      {reply.speech && (
        <p className="muted">
          {t.rehearsal.speech(reply.speech.seconds, reply.speech.per_minute)}{" "}
          {reply.speech.fillers.length > 0
            ? t.rehearsal.fillers(reply.speech.fillers.map(({ word, times }) => `${word} (${times})`).join(", "))
            : t.rehearsal.noFillers}
        </p>
      )}
    </div>
  ));
}

function Feedback({ review, run }: { review: RehearsalReview; run: Rehearsal }) {
  const t = useTexts();
  const { lang } = run.setup;
  return (
    <dl className="facts rehearsal-facts">
      {review.good && (
        <>
          <dt>{t.rehearsal.good}</dt>
          <dd lang={lang}>{review.good}</dd>
        </>
      )}
      {review.missing && (
        <>
          <dt>{t.rehearsal.missing}</dt>
          <dd lang={lang}>{review.missing}</dd>
        </>
      )}
      <dt>{t.rehearsal.strong}</dt>
      <dd>
        <p className="prose" lang={lang}>
          {review.strong}
        </p>
        {review.strong.includes("[") && <p className="muted">{t.rehearsal.strongHint}</p>}
      </dd>
      {lang === "en" && (
        <>
          <dt>{t.rehearsal.fixes}</dt>
          <dd>
            {review.fixes.length === 0 ? (
              t.rehearsal.noFixes
            ) : (
              <ul className="lines">
                {review.fixes.map((fix) => (
                  <li key={fix.said}>
                    <p>
                      <span className="muted">{t.rehearsal.said}:</span> <q lang="en">{fix.said}</q>
                    </p>
                    <p>
                      <span className="muted">{t.rehearsal.better}:</span> <q lang="en">{fix.better}</q>
                    </p>
                    <p className="muted" lang="en">
                      {fix.why}
                    </p>
                  </li>
                ))}
              </ul>
            )}
          </dd>
        </>
      )}
    </dl>
  );
}
