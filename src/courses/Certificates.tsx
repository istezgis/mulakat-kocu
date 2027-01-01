/** Sertifikalar: koşullar, ad, belge ve yazdırma. */
import { useState } from "react";
import { api, type Career, type CareerCertificate, type CoursePath, type Failure, type Settings, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";

const ALL = "all";
type Props = {
  career: Career;
  paths: CoursePath[];
  settings: Settings;
  onSave: (settings: Settings) => Promise<void>;
  /** Koşula götürür: modül, sınav ya da proje. */
  onPick: (path: string, item: string) => void;
};

export function Certificates({ career, paths, settings, onSave, onPick }: Props) {
  const t = useTexts();
  const [shown, setShown] = useState<string>();
  const [name, setName] = useState(settings.certificate_name);
  const [failure, setFailure] = useState<Failure>();
  const projects = career.stages.flatMap((stage) => stage.projects);
  const titleOf = (id: string) => (id === ALL ? t.courses.allTitle : (paths.find((one) => one.id === id)?.title ?? id));
  const save = async () => {
    if (name.trim() === settings.certificate_name) return;
    setFailure(undefined);
    try {
      await onSave({ ...settings, certificate_name: name.trim() });
    } catch (error) {
      setFailure(toFailure(error));
    }
  };

  const print = async () => {
    setFailure(undefined);
    try {
      await api.printCertificate();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };

  const open = career.certificates.find((one) => one.id === shown);
  if (open) {
    const path = paths.find((one) => one.id === open.id);
    return (
      <div className="certificate-screen">
        <div className="row">
          <button className="quiet" onClick={() => setShown(undefined)}>
            {t.courses.certificateBack}
          </button>
          {open.earned !== null && name.trim() !== "" && (
            <button className="primary" onClick={() => void print()}>
              {t.courses.print}
            </button>
          )}
        </div>
        {open.earned !== null && name.trim() === "" && <p className="notice">{t.courses.nameMissing}</p>}
        {failure && <ErrorNote failure={failure} />}
        <Document
          certificate={open}
          title={titleOf(open.id)}
          name={name.trim()}
          modules={path ? path.modules.length : new Set(paths.flatMap((one) => one.modules.map((row) => row.id))).size}
          projects={projects.filter((one) => one.path !== null && (!path || one.path === path.id)).map((one) => one.title)}
        />
      </div>
    );
  }

  const needTitle = (need: CareerCertificate["needs"][number]) =>
    need.kind === "final"
      ? t.courses.final
      : need.kind === "project"
        ? t.courses.projectNeed(projects.find((one) => one.id === need.id)?.title ?? need.id)
        : need.kind === "certificate"
          ? titleOf(need.id)
          : (paths.flatMap((one) => one.modules).find((one) => one.id === need.id)?.title ?? need.id);
  return (
    <div className="stack">
      <section>
        <p className="course-goal">{t.courses.certificatesHint}</p>
        <label className="certificate-name">
          {t.courses.nameLabel}
          <input
            type="text"
            value={name}
            maxLength={60}
            autoComplete="off"
            onChange={(event) => setName(event.target.value)}
            onBlur={() => void save()}
          />
        </label>
        <p className="muted">{t.courses.nameHint}</p>
        {failure && <ErrorNote failure={failure} onRetry={() => void save()} />}
      </section>
      <ol className="certificates">
        {career.certificates.map((one) => {
          const done = one.needs.filter((need) => need.done).length;
          return (
            <li key={one.id}>
              <Rings all={one.needs.length} done={done} />
              <div>
                <h2>{titleOf(one.id)}</h2>
                <p>
                  {one.earned === null
                    ? t.courses.needs(done, one.needs.length)
                    : t.courses.earnedOn(day(one.earned, t.locale))}
                </p>
                <details className="fold">
                  <summary>{t.courses.needsList}</summary>
                  <ul className="needs">
                    {one.needs.map((need) => (
                      <li key={need.id} className={need.done ? "done" : undefined}>
                        <span aria-hidden="true">{need.done ? "✓" : ""}</span>
                        {need.kind === "certificate" ? (
                          needTitle(need)
                        ) : (
                          <button
                            className="link"
                            onClick={() =>
                              onPick(
                                one.id,
                                need.kind === "module" ? need.id : `${need.kind === "final" ? "final" : "project"}:${need.id}`,
                              )
                            }
                          >
                            {needTitle(need)}
                          </button>
                        )}
                        {need.done && <span className="hidden-text">{t.courses.done}</span>}
                      </li>
                    ))}
                  </ul>
                </details>
                <button className={one.earned === null ? "quiet" : "secondary"} onClick={() => setShown(one.id)}>
                  {one.earned === null ? t.courses.sample : t.courses.openCertificate}
                </button>
              </div>
            </li>
          );
        })}
      </ol>
    </div>
  );
}

const day = (at: number, locale: string) =>
  new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", year: "numeric" }).format(at * 1000);

/** Ağaç halkaları: her koşul bir halka, tamamlananlar dolu çizgi. */
function Rings({ all, done }: { all: number; done: number }) {
  const step = 44 / all;
  return (
    <svg className="rings" viewBox="0 0 100 100" aria-hidden="true">
      {Array.from({ length: all }, (_, place) => (
        <ellipse
          key={place}
          className={place < done ? "done" : undefined}
          cx={50 + place * step * 0.03}
          cy={50 - place * step * 0.02}
          rx={(place + 1) * step}
          ry={(place + 1) * step * 0.975}
          transform={`rotate(${Math.sin(place * 0.7) * 20} 50 50)`}
        />
      ))}
      <circle cx="50" cy="50" r={Math.min(step * 0.6, 3)} />
    </svg>
  );
}

type DocumentProps = {
  certificate: CareerCertificate;
  title: string;
  name: string;
  modules: number;
  projects: string[];
};

function Document({ certificate, title, name, modules, projects }: DocumentProps) {
  const t = useTexts();
  const earned = certificate.earned;
  const all = certificate.id === ALL;
  return (
    <article className="certificate">
      <header>
        <strong>TUTOD</strong>
        <span>{t.courses.certificateKind}</span>
      </header>
      <div>
        <p className="certificate-owner">{name || t.courses.nameSample}</p>
        <p className="certificate-title">{title}</p>
        <p>{all ? t.courses.certificateAll(modules) : t.courses.certificateText(modules)}</p>
        <p>{t.courses.certificateProjects(projects)}</p>
      </div>
      <Rings all={modules} done={modules} />
      <footer>
        <span>{earned === null ? t.courses.sampleMark : day(earned, t.locale)}</span>
        <small>{t.courses.certificateNote}</small>
      </footer>
    </article>
  );
}
