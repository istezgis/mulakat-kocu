/** İşler: solda liste, sağda seçilen işin ayrıntısı ya da ilan ekleme. Dar pencerede ikisi sırayla görünür. */
import { useState } from "react";
import type { JobReadiness, Overview, Scope } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { AddJobs } from "../jobs/AddJobs";
import { JobDetail } from "../jobs/JobDetail";
import { JobNotches } from "../jobs/JobNotches";
import { useRequirementReader } from "../jobs/useRequirementReader";
import type { Loaded } from "../load";
import { ScoreText } from "../ui";

/** null: liste; geniş pencerede yanında ilk iş durur. */
export type JobChoice = number | "new" | null;

type Props = {
  overview: Overview;
  readiness: Loaded<JobReadiness[]>;
  selected: JobChoice;
  onSelect: (choice: JobChoice) => void;
  onStart: (scope: Scope, name?: string) => void;
  onChange: () => Promise<void>;
  onSolveCase: (job: number) => void;
};

export function Jobs({ overview, readiness, selected, onSelect, onStart, onChange, onSolveCase }: Props) {
  const t = useTexts();
  const { jobs, topics } = overview;
  const reader = useRequirementReader(onChange);
  const [notes, setNotes] = useState<string[]>([]);
  const adding = selected === "new" || jobs.length === 0;
  const job = adding ? undefined : (jobs.find((one) => one.id === selected) ?? jobs[0]);
  const ready = (id: number) => readiness.data?.find((one) => one.job === id);
  const select = (choice: JobChoice) => {
    setNotes([]);
    onSelect(choice);
    window.scrollTo(0, 0);
  };

  return (
    <div className={selected !== null || adding ? "split picked" : "split"}>
      <div className="split-list">
        <div className="spread">
          <h1>{t.jobs.title}</h1>
          {jobs.length > 0 && (
            <button className="secondary small" aria-pressed={adding} onClick={() => select("new")}>
              {t.jobs.add}
            </button>
          )}
        </div>
        {jobs.length === 0 && <p className="muted">{t.jobs.empty}</p>}
        {readiness.failure && <ErrorNote failure={readiness.failure} onRetry={() => void readiness.reload()} />}
        <ul className="job-lines">
          {jobs.map((one) => (
            <li key={one.id}>
              <button
                className="job-line"
                aria-current={job?.id === one.id ? "true" : undefined}
                onClick={() => select(one.id)}
              >
                <span className="job-who">
                  <strong>{one.company || one.role}</strong>
                  {one.company && <span className="muted">{one.role}</span>}
                </span>
                <ScoreText score={ready(one.id)?.score ?? null} />
                <JobNotches rows={ready(one.id)?.rows ?? []} />
              </button>
            </li>
          ))}
        </ul>
      </div>

      <div className="split-detail">
        {jobs.length > 0 && (
          <button className="quiet split-back" onClick={() => select(null)}>
            {t.jobs.back}
          </button>
        )}
        {notes.length > 0 && (
          <div className="notice" role="status">
            {notes.map((note) => (
              <p key={note}>{note}</p>
            ))}
          </div>
        )}
        {/* Gizlenir ama kapanmaz: okunan ilanlar başka işe bakınca kaybolmasın. */}
        <div className="stack" hidden={!adding}>
          <AddJobs
            topics={topics}
            onChange={onChange}
            onAdded={(id, added) => {
              onSelect(id);
              setNotes(added);
            }}
          />
        </div>
        {job && (
          <JobDetail
            key={job.id}
            job={job}
            topics={topics}
            readiness={ready(job.id)}
            reader={reader}
            onStart={onStart}
            onChange={onChange}
            onRemoved={() => select(null)}
            onSolveCase={() => onSolveCase(job.id)}
          />
        )}
      </div>
    </div>
  );
}
