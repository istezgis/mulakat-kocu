import { useState } from "react";
import { api, type Failure, type Job, type JobReadiness, type Scope, toFailure, type Topic } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { Confirm } from "../ui";
import { CompanyInfo } from "./CompanyInfo";
import { Documents } from "./Documents";
import { JobForm } from "./JobForm";
import { OtherRequirements } from "./OtherRequirements";
import { Requirements } from "./Requirements";
import type { CompanyFinder } from "./useCompanyFinder";
import type { RequirementReader } from "./useRequirementReader";

/** Değişikliği yapar ve ekranı tazeler. Başaramazsa hatayı sayfada gösterir ve `false` döner. */
export type Act = (work: () => Promise<unknown>) => Promise<boolean>;

type Props = {
  job: Job;
  topics: Topic[];
  readiness: JobReadiness | undefined;
  reader: RequirementReader;
  finder: CompanyFinder;
  onStart: (scope: Scope, name?: string) => void;
  onChange: () => Promise<void>;
  onRemoved: () => void;
  onSolveCase: () => void;
  onRehearse: () => void;
};

export function JobDetail({ job, topics, readiness, reader, finder, onStart, onChange, onRemoved, onSolveCase, onRehearse }: Props) {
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

  const rows = readiness?.rows ?? [];
  const open = rows.filter((row) => row.state !== "ready").map((row) => row.topic);
  const measured = readiness?.score ?? null;
  // Açığı yoksa ya da şart listesi boşsa işin bütün konuları çalışılır.
  const ids = open.length > 0 ? [...new Set(open)] : job.topics;

  return (
    <article className="stack">
      <header className="screen-head">
        <div>
          <h1>{measured === null ? t.jobs.noScore(name) : t.jobs.score(name, t.common.percent(measured))}</h1>
          <p className="muted">
            {[job.company && job.role, readiness?.gap && t.jobs.gap(readiness.gap.text, readiness.gap.jobs)]
              .filter(Boolean)
              .join(". ")}
          </p>
          {job.status && <p>{t.jobs.status(job.status)}</p>}
          {readiness?.rehearsal && (
            <p className="muted">
              {t.rehearsal.last(
                t.common.percent(readiness.rehearsal.score),
                new Intl.DateTimeFormat(t.locale, { dateStyle: "medium" }).format(readiness.rehearsal.at * 1000),
              )}
            </p>
          )}
        </div>
        <div className="row">
          <button className="secondary" disabled={ids.length === 0} onClick={() => onStart({ mode: "topics", ids }, name)}>
            {measured !== null && open.length > 0 ? t.jobs.studyGaps : t.jobs.study}
          </button>
          <button className="secondary" onClick={onSolveCase}>
            {t.jobs.solveCase}
          </button>
          <button className="secondary" onClick={onRehearse}>
            {t.rehearsal.practise}
          </button>
        </div>
      </header>
      {failure && <ErrorNote failure={failure} />}

      <Requirements job={job} topics={topics} readiness={readiness} reader={reader} act={act} onStart={onStart} />
      <CompanyInfo job={job} finder={finder} />
      <div className="job-more">
        <OtherRequirements others={readiness?.others ?? []} act={act} />
        <Documents job={job} act={act} />
        <section className={editing ? "whole" : undefined}>
          <div className="spread">
            <h2>{t.jobs.topics}</h2>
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
            <p>{job.topics.map((id) => topics.find((topic) => topic.id === id)?.name ?? id).join(", ")}</p>
          )}
          {!job.from_posting && !editing && <p className="muted">{t.jobs.inferred}</p>}
        </section>
      </div>

      <Confirm
        label={t.jobs.removeJob}
        question={t.jobs.removeAsk(name)}
        onConfirm={() => void act(() => api.removeJob(job.id)).then((done) => done && onRemoved())}
      />
    </article>
  );
}
