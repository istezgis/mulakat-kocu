/** Şirket hakkında: her satırın kaynağı ve tarihi yanında durur, bulunamayan yazıyla söylenir. */
import { api, type Company, type Fact, type Job } from "../api";
import { cost } from "../cost";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useLoad } from "../load";
import { useMentor } from "../mentor/MentorContext";
import { Busy, Cost, ExternalLink } from "../ui";
import type { CompanyFinder } from "./useCompanyFinder";

const PARTS = ["about", "products", "technologies", "news", "reasons"] as const;

export function CompanyInfo({ job, finder }: { job: Job; finder: CompanyFinder }) {
  const t = useTexts();
  const { statuses, connected, withMentor } = useMentor();
  // Şirket adı düzeltilirse başka bir kayda bakılır.
  const view = useLoad(() => api.company(job.id), `${job.company}/${finder.done}`);
  const find = () => withMentor(() => void finder.find(job.id));
  if (!view.data) return view.failure ? <ErrorNote failure={view.failure} onRetry={() => void view.reload()} /> : null;

  const { skip, company, stale } = view.data;
  const failure = finder.failed?.job === job.id ? finder.failed.failure : undefined;
  return (
    <section className="company">
      <div className="spread">
        <h2>{t.company.title}</h2>
        {!skip && company && finder.finding !== job.id && (
          <button className="quiet" disabled={finder.finding !== undefined} onClick={find}>
            {t.company.refresh}
          </button>
        )}
      </div>
      {skip && <p className="muted">{t.company[skip]}</p>}
      {!skip && company && (
        <>
          {company.found === "employer" ? <Facts company={company} /> : <p>{t.company[company.found]}</p>}
          <p className="muted">
            {t.company.fetched(new Date(company.at * 1000).toLocaleDateString(t.locale, { dateStyle: "long" }))}
            {stale && ` ${t.company.stale}`}
            {company.found === "employer" && ` ${t.company.checked}`}
          </p>
        </>
      )}
      {failure && <ErrorNote failure={failure} onRetry={find} />}
      {finder.finding === job.id && <Busy onCancel={finder.cancel}>{t.company.finding}</Busy>}
      {!skip && !company && finder.finding !== job.id && (
        <>
          <p className="muted">{t.company.intro}</p>
          <button className="secondary" disabled={!statuses || finder.finding !== undefined} onClick={find}>
            {statuses && !connected ? t.mentor.connectAny : t.company.find}
          </button>
        </>
      )}
      {!skip && connected && finder.finding !== job.id && <Cost tokens={cost.company()} />}
    </section>
  );
}

function Facts({ company }: { company: Company }) {
  const t = useTexts();
  return (
    <dl className="company-parts">
      {PARTS.map((part) => (
        <div key={part}>
          <dt>{t.company.parts[part]}</dt>
          <dd>
            {company[part].length === 0 && <p className="muted">{t.company.missing}</p>}
            {company[part].map((fact) => (
              <p key={fact.text}>
                {fact.text} <Source fact={fact} />
              </p>
            ))}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Source({ fact: { url, date } }: { fact: Fact }) {
  const t = useTexts();
  return (
    <span className="company-source">
      <ExternalLink url={url}>{new URL(url).hostname.replace(/^www\./, "")}</ExternalLink>
      {date && `, ${readDate(date, t.locale)}`}
    </span>
  );
}

/** "2026-11" → "Kasım 2026". Gün bilinmiyorsa uydurulmaz. */
function readDate(date: string, locale: string): string {
  const [year, month, day] = date.split("-").map(Number);
  if (year === undefined || month === undefined) return date;
  const format: Intl.DateTimeFormatOptions = { year: "numeric", month: "long", day: day === undefined ? undefined : "numeric" };
  return new Date(year, month - 1, day ?? 1).toLocaleDateString(locale, format);
}
