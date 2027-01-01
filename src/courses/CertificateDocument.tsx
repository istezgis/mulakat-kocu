/** Sertifika belgesi: ekranda ve yazdırınca aynı çizim. */
import type { CareerCertificate, CoursePath } from "../api";
import { BrandMark } from "../BrandMark";
import { useTexts } from "../i18n";
import { Forest } from "./Forest";

/** Dört eğitimin hepsini tamamlayana verilen sertifikanın kimliği. */
export const ALL = "all";

type Props = {
  certificate: CareerCertificate;
  /** Bütün eğitimler; modül sayısı bunlardan gelir, ortak modül bir kez sayılır. */
  paths: CoursePath[];
  name: string;
  projects: { id: string; title: string }[];
};

export function CertificateDocument({ certificate, paths, name, projects }: Props) {
  const t = useTexts();
  const { id, earned } = certificate;
  const modules = new Set(
    paths.filter((path) => id === ALL || path.id === id).flatMap((path) => path.modules.map((module) => module.id)),
  ).size;
  const owner = name || t.courses.nameSample;
  const length = [...owner].length;
  return (
    <article className={earned === null ? "certificate is-sample" : "certificate"}>
      <Forest seed={id} />
      {/* Kutu kendi cqw birimini kullanamaz, bu yüzden içte bir kat daha var. */}
      <div className="certificate-sheet">
        <header className="certificate-person">
          <BrandMark />
          <p className="certificate-kind">{t.courses.certificateKind}</p>
          {earned === null && <p className="certificate-sample">{t.courses.sampleWord}</p>}
          <p className={`certificate-owner${length > 24 ? " is-long" : ""}`}>{owner}</p>
          <p className="certificate-title">{t.courses.certificateTitles[id] ?? id}</p>
          <p className="certificate-result">
            {id === ALL
              ? t.courses.certificateAll(modules, earned !== null)
              : t.courses.certificateText(modules, earned !== null)}
          </p>
        </header>
        <div className="certificate-lists">
          <section>
            <h2>{t.courses.certificateTopics}</h2>
            <ul>
              {(t.courses.certificateTopicList[id] ?? []).map((topic) => (
                <li key={topic}>{topic}</li>
              ))}
            </ul>
          </section>
          <section>
            <h2>{t.courses.certificateProjects(projects.length)}</h2>
            <ul>
              {projects.map((project) => (
                <li key={project.id}>{t.courses.certificateProjectNames[project.id] ?? project.title}</li>
              ))}
            </ul>
            <p className="certificate-unchecked">{t.courses.certificateUnchecked(projects.length)}</p>
          </section>
        </div>
        <footer className="certificate-foot">
          <p className="certificate-date">{earned === null ? t.courses.sampleMark : day(earned, t.locale)}</p>
          <p className="certificate-note">{t.courses.certificateNote}</p>
        </footer>
      </div>
    </article>
  );
}

export const day = (at: number, locale: string) =>
  new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", year: "numeric" }).format(at * 1000);
