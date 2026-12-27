import { useState } from "react";
import { api, type Failure, type Job, type Scope, type Topic, toFailure } from "../api";
import { useTexts } from "../i18n";
import { ErrorNote } from "../ui";

type Props = {
  jobs: Job[];
  topics: Topic[];
  onStart: (scope: Scope) => void;
  onChange: () => Promise<void>;
};

export function Jobs({ jobs, topics, onStart, onChange }: Props) {
  const t = useTexts();
  const nameOf = (id: string) => topics.find((topic) => topic.id === id)?.name ?? id;
  return (
    <>
      <h1>{t.jobs.title}</h1>
      {jobs.length === 0 && <p className="muted">{t.jobs.empty}</p>}
      <AddJob open={jobs.length === 0} onChange={onChange} />
      <ul className="rows">
        {jobs.map((job, index) => (
          <li key={index}>
            <details className="grow">
              <summary>
                <span className="job-name">{job.company || job.role}</span>
                {job.company && <span className="job-role">{job.role}</span>}
                <span className="muted">
                  {job.score === null
                    ? t.jobs.unmeasured(job.topics.length)
                    : t.jobs.ready(job.score, job.measured, job.topics.length)}
                </span>
              </summary>
              <p>{job.topics.map(nameOf).join(", ")}</p>
              {!job.from_posting && <p className="muted">{t.jobs.inferred}</p>}
              <button
                className="quiet"
                onClick={() => void api.removeJob(job.company, job.role).then(onChange)}
              >
                {t.jobs.remove}
              </button>
            </details>
            <button
              className="quiet"
              aria-label={`${job.company} ${job.role}: ${t.jobs.study}`}
              onClick={() => onStart({ mode: "topics", ids: job.topics })}
            >
              {t.jobs.study}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

function AddJob({ open, onChange }: { open: boolean; onChange: () => Promise<void> }) {
  const t = useTexts();
  const [posting, setPosting] = useState("");
  const [reading, setReading] = useState(false);
  const [message, setMessage] = useState("");
  const [failure, setFailure] = useState<Failure>();

  const run = async (work: () => Promise<string>) => {
    setFailure(undefined);
    setMessage("");
    try {
      setMessage(await work());
      await onChange();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };

  const add = async () => {
    setReading(true);
    await run(async () => {
      await api.addJobFromPosting(posting);
      setPosting("");
      return "";
    });
    setReading(false);
  };

  return (
    <details className="adding" open={open}>
      <summary>{t.jobs.add}</summary>
      <label htmlFor="posting">{t.jobs.paste}</label>
      <textarea id="posting" rows={5} value={posting} onChange={(event) => setPosting(event.target.value)} />
      <p className="muted">{t.jobs.addHint}</p>
      <div className="row">
        <button className="secondary" disabled={reading || posting.trim() === ""} onClick={() => void add()}>
          {reading ? t.jobs.reading : t.jobs.save}
        </button>
        <label className="file quiet">
          {t.jobs.import}
          <input
            type="file"
            accept="application/json,.json"
            onChange={(event) => {
              const file = event.target.files?.[0];
              // Aynı dosya yeniden seçilebilsin diye alanı boşalt.
              event.target.value = "";
              if (file) void run(async () => t.jobs.imported(await api.importJobs(await file.text())));
            }}
          />
        </label>
        <span className="muted">{t.jobs.importHint}</span>
      </div>
      {message && <p role="status">{message}</p>}
      {failure && <ErrorNote failure={failure} />}
    </details>
  );
}
