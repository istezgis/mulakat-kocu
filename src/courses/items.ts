/** Soldaki listenin sırası: bir eğitim ya da dört eğitimi kapsayan seviyeler. */
import type { Career, CareerProject, CourseModule, CoursePath } from "../api";

export type Item =
  | { kind: "module"; id: string; module: CourseModule }
  | { kind: "final"; id: string; path: CoursePath }
  | { kind: "project"; id: string; project: CareerProject; done: boolean };
export type Group = { id: string; title?: string; goal?: string; items: Item[] };

export const isDone = (item: Item) =>
  item.kind === "module" ? item.module.exam.passed : item.kind === "final" ? item.path.exam.passed : item.done;

const project = (one: CareerProject, career: Career): Item => ({
  kind: "project",
  id: `project:${one.id}`,
  project: one,
  done: career.projects_done.includes(one.id),
});
const moduleItem = (module: CourseModule): Item => ({ kind: "module", id: module.id, module });
const finalItem = (path: CoursePath): Item => ({ kind: "final", id: path.exam.id, path });

/** Tek eğitim: modüller, bitirme sınavı, sertifikanın istediği proje. */
export function ofPath(path: CoursePath, career: Career): Group[] {
  const projects = career.stages.flatMap((stage) => stage.projects).filter((one) => one.path === path.id);
  return [
    {
      id: path.id,
      items: [...path.modules.map(moduleItem), finalItem(path), ...projects.map((one) => project(one, career))],
    },
  ];
}

/** Bütün meslekler: her modül bir kez. Bir eğitimin sınavı, projesinin durduğu seviyede gelir. */
export function ofAll(paths: CoursePath[], career: Career): Group[] {
  const modules = new Map(paths.flatMap((path) => path.modules).map((one) => [one.id, one]));
  return career.stages.map((stage) => ({
    id: stage.id,
    title: stage.title,
    goal: stage.goal,
    items: [
      ...stage.modules.flatMap((id) => modules.get(id) ?? []).map(moduleItem),
      ...stage.projects.flatMap((one) => {
        const path = paths.find((row) => row.id === one.path);
        return [...(path ? [finalItem(path)] : []), project(one, career)];
      }),
    ],
  }));
}
