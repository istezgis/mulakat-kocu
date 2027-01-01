/** Meslekler: bir yapay zekâ işinin başından sonuna kimin ne yaptığı ve her mesleğin tanımı. */
import { Fragment, useState } from "react";
import type { Career, CoursePath } from "../api";
import { useTexts } from "../i18n";
import { ExternalLink } from "../ui";

type Props = { career: Career; paths: CoursePath[]; onModule: (id: string) => void; onPath: (id: string) => void };

export function Roles({ career, paths, onModule, onPath }: Props) {
  const t = useTexts();
  const [chosen, setChosen] = useState(career.roles[0]?.path);
  const [open, setOpen] = useState<string>();
  const moduleTitle = (id: string) => paths.flatMap((path) => path.modules).find((one) => one.id === id)?.title ?? id;
  const role = career.roles.find((one) => one.path === chosen);
  return (
    <div className="stack roles">
      <section>
        <h2>{t.courses.map}</h2>
        <p className="muted">{t.courses.mapHint}</p>
        <div className="role-map">
          <table>
            <thead>
              <tr>
                <td />
                {career.roles.map((one) => (
                  <th key={one.path} scope="col">
                    <button aria-pressed={one.path === chosen} onClick={() => setChosen(one.path)}>
                      {one.title}
                    </button>
                  </th>
                ))}
              </tr>
            </thead>
            {career.phases.map((phase) => (
              <tbody key={phase.title}>
                <tr>
                  <th className="phase" colSpan={career.roles.length + 1} scope="rowgroup">
                    {phase.title}
                  </th>
                </tr>
                {phase.work.map((work) => (
                  <Fragment key={work.title}>
                    <tr>
                      <th scope="row">
                        <button
                          aria-expanded={open === work.title}
                          onClick={() => setOpen(open === work.title ? undefined : work.title)}
                        >
                          {work.title}
                        </button>
                      </th>
                      {work.parts.map((share, place) => (
                        <td
                          key={career.roles[place]?.path}
                          className={share}
                          data-chosen={career.roles[place]?.path === chosen || undefined}
                        >
                          {t.courses.shares[share]}
                        </td>
                      ))}
                    </tr>
                    {open === work.title && (
                      <tr className="work-note">
                        <td colSpan={career.roles.length + 1}>
                          <p>{work.note}</p>
                          <button className="quiet" onClick={() => onModule(work.module)}>
                            {t.courses.learnHere(moduleTitle(work.module))}
                          </button>
                        </td>
                      </tr>
                    )}
                  </Fragment>
                ))}
              </tbody>
            ))}
          </table>
        </div>
      </section>
      {role && (
        <section aria-live="polite">
          <p>
            <span className="toggle" role="group" aria-label={t.courses.rolePick}>
              {career.roles.map((one) => (
                <button key={one.path} aria-pressed={one.path === chosen} onClick={() => setChosen(one.path)}>
                  {one.title}
                </button>
              ))}
            </span>
          </p>
          <div className="role">
            <h2>{role.title}</h2>
            <p className="role-question">{role.question}</p>
            <p>
              {role.short} {role.about}
            </p>
            <div className="role-lists">
              <List title={t.courses.owns} items={role.owns} />
              <List title={t.courses.makes} items={role.makes} />
              <List title={t.courses.leaves} items={role.leaves} />
            </div>
            <dl>
              <dt>{t.courses.judged}</dt>
              <dd>{role.judged}</dd>
              <dt>{t.courses.trap}</dt>
              <dd>{role.trap}</dd>
            </dl>
            <button className="secondary" onClick={() => onPath(role.path)}>{t.courses.openPath}</button>
          </div>
        </section>
      )}
      <section>
        <h2>{t.courses.sameJob}</h2>
        <p className="muted">{t.courses.sameJobHint}</p>
        <dl className="scenes">
          {career.roles.map((one) => (
            <div key={one.path}>
              <dt>{one.title}</dt>
              <dd>{one.scene}</dd>
            </div>
          ))}
        </dl>
      </section>
      <section>
        <h2>{t.courses.others}</h2>
        <dl className="scenes">
          {career.others.map((one) => (
            <div key={one.title}>
              <dt>{one.title}</dt>
              <dd>{one.does}</dd>
            </div>
          ))}
        </dl>
      </section>
      <section>
        <h3>{t.courses.sources}</h3>
        <p className="muted">{t.courses.rolesVary}</p>
        <ul className="videos">
          {career.sources.map((source) => (
            <li key={source.url}>
              <ExternalLink url={source.url}>{source.title}</ExternalLink>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}

function List({ title, items }: { title: string; items: string[] }) {
  return (
    <div>
      <h3>{title}</h3>
      <ul className="bullets">
        {items.map((item) => (
          <li key={item}>{item}</li>
        ))}
      </ul>
    </div>
  );
}
