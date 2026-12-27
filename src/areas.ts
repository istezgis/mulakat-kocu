/** Konuların alanları. Alan yalnızca yazıyla başlık olur; renk konunun durumunu anlatır, alanını değil. */
import type { Topic } from "./api";

const AREAS = ["code", "architecture", "data", "infrastructure", "ai", "business", "own"] as const;
export type Area = (typeof AREAS)[number];

const TOPIC_AREAS: Record<string, Area> = {
  csharp: "code",
  aspnet: "code",
  efcore: "code",
  python: "code",
  rust: "code",
  frontend: "code",
  architecture: "architecture",
  microservices: "architecture",
  "system-design": "architecture",
  sql: "data",
  nosql: "data",
  kubernetes: "infrastructure",
  security: "infrastructure",
  llm: "ai",
  agents: "ai",
  payments: "business",
  finance: "business",
  leadership: "business",
};
const ORDER = Object.keys(TOPIC_AREAS);

/** Listede olmayan konu kullanıcınındır. */
export const areaOf = (id: string): Area => TOPIC_AREAS[id] ?? "own";

/** Sıra sabittir: skor değişince konu alanının içinde yer değiştirmez, göz onu aynı yerde bulur. */
export function byArea(topics: Topic[]): { area: Area; topics: Topic[] }[] {
  const place = (topic: Topic) => ORDER.indexOf(topic.id);
  return AREAS.map((area) => ({
    area,
    topics: topics.filter((topic) => areaOf(topic.id) === area).sort((a, b) => place(a) - place(b)),
  })).filter((group) => group.topics.length > 0);
}
