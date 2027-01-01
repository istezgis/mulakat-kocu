/** Sertifika belgesi: ekranda ve yazdırınca aynı çizim. */
import type { CareerCertificate, CoursePath } from "../api";
import { useTexts } from "../i18n";

/** Dört eğitimin hepsini tamamlayana verilen sertifikanın kimliği. */
export const ALL = "all";

type Props = {
  certificate: CareerCertificate;
  /** Bütün eğitimler; `all` belgesinde çizgiler bunlara göre gruplanır. */
  paths: CoursePath[];
  name: string;
  projects: { id: string; title: string }[];
};

export function CertificateDocument({ certificate, paths, name, projects }: Props) {
  const t = useTexts();
  const { id, earned } = certificate;
  const groups = groupsOf(id, paths);
  const modules = groups.reduce((sum, count) => sum + count, 0);
  const owner = name || t.courses.nameSample;
  const length = [...owner].length;
  return (
    <article className={earned === null ? "certificate is-sample" : "certificate"}>
      {/* Kutu kendi cqw birimini kullanamaz, bu yüzden içte bir kat daha var. */}
      <div className="certificate-sheet">
        <header className="certificate-person">
          {earned === null && <p className="certificate-sample">{t.courses.sampleWord}</p>}
          <p className="certificate-kind">
            <strong>TUTOD</strong> {t.courses.certificateKind}
          </p>
          <p className={`certificate-owner${length > 40 ? " is-longer" : length > 24 ? " is-long" : ""}`}>{owner}</p>
          <p className="certificate-title">{t.courses.certificateTitles[id] ?? id}</p>
          <p className="certificate-result">
            {id === ALL
              ? t.courses.certificateAll(modules, earned !== null)
              : t.courses.certificateText(modules, earned !== null)}
          </p>
        </header>
        <Mark groups={groups} sample={earned === null} />
        <section className="certificate-topics">
          <h2>{t.courses.certificateTopics}</h2>
          <ul>
            {(t.courses.certificateTopicList[id] ?? []).map((topic) => (
              <li key={topic}>{topic}</li>
            ))}
          </ul>
        </section>
        <section className="certificate-project">
          <h2>{t.courses.certificateProjects(projects.length)}</h2>
          <ul>
            {projects.map((project) => (
              <li key={project.id}>{t.courses.certificateProjectNames[project.id] ?? project.title}</li>
            ))}
          </ul>
          <p className="certificate-unchecked">{t.courses.certificateUnchecked(projects.length)}</p>
        </section>
        <p className="certificate-date">{earned === null ? t.courses.sampleMark : day(earned, t.locale)}</p>
        <p className="certificate-note">{t.courses.certificateNote}</p>
      </div>
    </article>
  );
}

export const day = (at: number, locale: string) =>
  new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", year: "numeric" }).format(at * 1000);

/** Tek eğitimde modül sayısı; `all` için her eğitimin kattığı yeni modüller, ortak modül bir kez sayılır. */
function groupsOf(id: string, paths: CoursePath[]): number[] {
  if (id !== ALL) return [paths.find((path) => path.id === id)?.modules.length ?? 0];
  const seen = new Set<string>();
  return paths.map((path) => {
    const before = seen.size;
    path.modules.forEach((module) => seen.add(module.id));
    return seen.size - before;
  });
}

// Ölçüler BrandMark.tsx ile aynı: kalınlık, yayın merkezi ve yarıçapı, üst çizginin yeri.
const BAND = 148;
const CENTER = { x: 512, y: 546 };
const RADIUS = 176;
const BAR = 306;
const DOT = 62;
/** Gruplar arasında boş bırakılan çizgi sayısı. */
const GAP = 1.7;
const DOT_GAP = 5.5;
const round = (value: number) => Number(value.toFixed(2));

/** TUTOD simgesi: her modül sınavı bir çizgi, bitirme sınavı ortadaki nokta. */
function Mark({ groups, sample }: { groups: number[]; sample: boolean }) {
  const places = groups.reduce((sum, count) => sum + count, 0) + GAP * (groups.length - 1);
  // Çizgi, aralığın yarısıdır; ilk ve son çizgi bandın kenarına oturur.
  const pitch = BAND / (places - 0.5);
  const line = pitch / 2;
  const foot = round(BAR + BAND / 2 - line / 2);
  const lines = groups.map((count, group) => {
    const start = groups.slice(0, group).reduce((sum, one) => sum + one + GAP, 0);
    return Array.from({ length: count }, (_, place) => {
      const offset = line / 2 + (start + place) * pitch;
      const y = round(BAR - BAND / 2 + offset);
      const r = round(RADIUS + BAND / 2 - offset);
      return `M196 ${y}H486M538 ${y}H828M${round(CENTER.x - r)} ${foot}V${CENTER.y}a${r} ${r} 0 0 0 ${round(2 * r)} 0V${foot}`;
    }).join("");
  });
  // Alınmamış belgede nokta boş bir halkadır; çizgi kalınlığı dış ölçüyü büyütmez.
  const inset = sample ? line / 2 : 0;
  return (
    <svg className="certificate-mark" viewBox="196 232 632 570" strokeWidth={round(line)} aria-hidden="true">
      <path d={lines.join("")} />
      {groups.length === 1 ? (
        <circle className="final" cx={CENTER.x} cy={CENTER.y} r={round(DOT - inset)} />
      ) : (
        groups.map((_, place) => (
          <path key={place} className="final" d={slice(place, groups.length, DOT - inset, inset)} />
        ))
      )}
    </svg>
  );
}

/** Noktanın yatay dilimi: her bitirme sınavına bir dilim. */
function slice(place: number, count: number, radius: number, inset: number) {
  const height = (2 * DOT - DOT_GAP * (count - 1)) / count;
  const top = -DOT + place * (height + DOT_GAP) + inset;
  const end = top + height - 2 * inset;
  const half = (y: number) => Math.sqrt(Math.max(0, radius * radius - y * y));
  const at = (x: number, y: number) => `${round(CENTER.x + x)} ${round(CENTER.y + y)}`;
  const arc = `A${round(radius)} ${round(radius)} 0 0 1`;
  return `M${at(-half(top), top)}L${at(half(top), top)}${arc} ${at(half(end), end)}L${at(-half(end), end)}${arc} ${at(-half(top), top)}z`;
}
