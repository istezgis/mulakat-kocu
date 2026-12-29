/**
 * Uzun işlerin yaklaşık token harcaması: girdi, önbellek ve çıktı birlikte.
 * 29 Aralık 2026'da Claude ile ölçülen isteklerden yuvarlandı; ölçüm docs/02-mentor.md içinde.
 */
export const cost = {
  exercise: (questions: number) => questions * 7_000,
  company: () => 100_000,
  rehearsal: (minutes: number) => 5_000 + minutes * 1_500,
};
