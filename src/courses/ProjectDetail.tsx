/** Programın dışında yapılan gerçek iş. Yapıldığını kullanıcı söyler, sertifika bunu ayrıca yazar. */
import { useState } from "react";
import { api, type CareerProject, type Failure, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";

type Props = { project: CareerProject; done: boolean; path: string | undefined; onChange: () => Promise<void> };

export function ProjectDetail({ project, done, path, onChange }: Props) {
  const t = useTexts();
  const [failure, setFailure] = useState<Failure>();
  const mark = async (value: boolean) => {
    setFailure(undefined);
    try {
      await api.markProject(project.id, value);
      await onChange();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };
  return (
    <>
      <header className="module-head">
        <h2>{project.title}</h2>
        <p>{project.brief}</p>
        {path && <p className="muted">{t.courses.projectFor(path)}</p>}
      </header>
      <section>
        <h3>{t.courses.projectSteps}</h3>
        <ol className="project-steps">
          {project.steps.map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      </section>
      <section>
        <h3>{t.courses.labDone}</h3>
        <div className="panel lab">
          <ul className="bullets">
            {project.done.map((one) => (
              <li key={one}>{one}</li>
            ))}
          </ul>
          <label className="check">
            <input type="checkbox" checked={done} onChange={(event) => void mark(event.target.checked)} />
            {t.courses.projectMark}
          </label>
          {failure && <ErrorNote failure={failure} />}
        </div>
      </section>
      <section>
        <h3>{t.courses.projectShow}</h3>
        <p>{project.show}</p>
      </section>
    </>
  );
}
