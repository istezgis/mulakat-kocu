/**
 * Konuların alanları. Alan rengi her yerde aynı bilgiyi taşır: harita, soru etiketi,
 * iş satırları ve skor tablosu. Renkler styles/tokens.css içindedir.
 */
import type { Topic } from "./api";

export const AREAS = ["code", "architecture", "data", "infrastructure", "ai", "business", "own"] as const;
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

/** Listede olmayan konu kullanıcınındır; nötr renk alır. */
export const areaOf = (id: string | null | undefined): Area => (id && TOPIC_AREAS[id]) || "own";

/** Sıra sabittir: skor değişince konu haritada yer değiştirmez, göz onu aynı yerde bulur. */
export function byArea(topics: Topic[]): { area: Area; topics: Topic[] }[] {
  const place = (topic: Topic) => ORDER.indexOf(topic.id);
  return AREAS.map((area) => ({
    area,
    topics: topics.filter((topic) => areaOf(topic.id) === area).sort((a, b) => place(a) - place(b)),
  })).filter((group) => group.topics.length > 0);
}
