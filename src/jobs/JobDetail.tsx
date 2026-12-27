import { useState } from "react";
import { api, type Failure, type Job, type JobReadiness, type Scope, toFailure, type Topic } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { Confirm, TopicName } from "../ui";
import { Documents } from "./Documents";
import { JobForm } from "./JobForm";
import { OtherRequirements } from "./OtherRequirements";
import { Requirements } from "./Requirements";
import type { RequirementReader } from "./useRequirementReader";

/** Değişikliği yapar ve ekranı tazeler. Başaramazsa hatayı sayfada gösterir ve `false` döner. */
export type Act = (work: () => Promise<unknown>) => Promise<boolean>;

type Props = {
  job: Job;
  topics: Topic[];
  readiness: JobReadiness | undefined;
  reader: RequirementReader;
  onStart: (scope: Scope, name?: string) => void;
  onChange: () => Promise<void>;
  onRemoved: () => void;
  onSolveCase: () => void;
};

export function JobDetail({ job, topics, readiness, reader, onStart, onChange, onRemoved, onSolveCase }: Props) {
  const t = useTexts();
  const [editing, setEditing] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const name = job.company || job.role;

  const act: Act = async (work) => {
    setFailure(undefined);
    try {
      await work();
      await onChange();
      return true;
    } catch (error) {
      setFailure(toFailure(error));
      return false;
    }
  };

  return (
    <article className="stack">
      <header className="job-head">
        <div>
          <h2 className="job-title">{name}</h2>
          {job.company && <p>{job.role}</p>}
        </div>
        <div className="row">
          <button
            className="primary"
            disabled={job.topics.length === 0}
            onClick={() => onStart({ mode: "topics", ids: job.topics }, name)}
          >
            {t.jobs.study}
          </button>
          <button className="secondary" onClick={onSolveCase}>
            {t.jobs.solveCase}
          </button>
        </div>
      </header>
      {failure && <ErrorNote failure={failure} />}

      {readiness && (
        <p className="job-score">
          <strong>
            {readiness.score === null ? t.jobs.noScore : t.jobs.score(t.common.percent(readiness.score))}
          </strong>
          {readiness.rows.length > 0 && <span>{t.jobs.unmeasured(readiness.unmeasured)}</span>}
          {readiness.gap && <span>{t.jobs.gap(readiness.gap.text, readiness.gap.jobs)}</span>}
        </p>
      )}

      <Requirements job={job} topics={topics} readiness={readiness} reader={reader} act={act} onStart={onStart} />
      <OtherRequirements others={readiness?.others ?? []} act={act} />
      <Documents job={job} act={act} />

      <section>
        <div className="spread">
          <h3>{t.jobs.topics}</h3>
          {!editing && (
            <button className="quiet" onClick={() => setEditing(true)}>
              {t.jobs.editJob}
            </button>
          )}
        </div>
        {editing ? (
          <JobForm
            topics={topics}
            start={job}
            submit={t.common.save}
            onCancel={() => setEditing(false)}
            onSubmit={async ({ company, role, from_posting, topics }) => {
              if (await act(() => api.updateJob(job.id, { company, role, from_posting, topics }))) setEditing(false);
            }}
          />
        ) : (
          <ul className="topic-list">
            {job.topics.map((id) => (
              <li key={id}>
                <TopicName id={id} name={topics.find((topic) => topic.id === id)?.name ?? id} />
              </li>
            ))}
          </ul>
        )}
        {!job.from_posting && !editing && <p className="muted">{t.jobs.inferred}</p>}
      </section>

      <Confirm
        label={t.jobs.removeJob}
        question={t.jobs.removeAsk(name)}
        onConfirm={() => void act(() => api.removeJob(job.id)).then((done) => done && onRemoved())}
      />
    </article>
  );
}
