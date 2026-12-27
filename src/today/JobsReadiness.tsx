import type { JobReadiness } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { JobNotches } from "../jobs/JobNotches";
import type { Loaded } from "../load";
import type { JobChoice } from "../screens/Jobs";
import { Busy, ScoreText } from "../ui";

const SHOWN = 5;

export function JobsReadiness({ readiness, onOpen }: { readiness: Loaded<JobReadiness[]>; onOpen: (id: JobChoice) => void }) {
  const t = useTexts();
  const { data, failure, reload } = readiness;
  // Birden çok işte ortak olan açık öne alınır: tek konu çalışmak hepsine yarar.
  const shared = data?.map((job) => job.gap).filter((gap) => gap !== null).sort((a, b) => b.jobs - a.jobs)[0];
  return (
    <section aria-label={t.today.jobs}>
      <div className="spread">
        <h2>{t.today.jobs}</h2>
        {data && data.length > 0 && (
          <button className="quiet" onClick={() => onOpen(null)}>
            {t.today.allJobs}
          </button>
        )}
      </div>
      {failure ? (
        <ErrorNote failure={failure} onRetry={() => void reload()} />
      ) : !data ? (
        <Busy>{t.common.loading}</Busy>
      ) : data.length === 0 ? (
        <>
          <p className="muted">{t.today.jobsEmpty}</p>
          <button className="secondary" onClick={() => onOpen("new")}>
            {t.today.addJob}
          </button>
        </>
      ) : (
        <>
          <ul className="job-lines">
            {data.slice(0, SHOWN).map((job) => (
              <li key={job.job}>
                <button className="job-line" onClick={() => onOpen(job.job)}>
                  <span className="job-who">
                    <strong>{job.company || job.role}</strong>
                    {job.company && <span className="muted">{job.role}</span>}
                  </span>
                  <ScoreText score={job.score} />
                  <JobNotches rows={job.rows} />
                </button>
              </li>
            ))}
          </ul>
          {shared && <p className="muted">{t.jobs.gap(shared.text, shared.jobs)}</p>}
        </>
      )}
    </section>
  );
}
