import type { Limit } from "../api";
import type { Texts } from "../i18n";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const SHAPE = /^(?:([A-Z][a-z]{2}) (\d{1,2})(?:, (\d{4}))? at )?(\d{1,2})(?::(\d{2}))?(am|pm)$/;

/**
 * Claude yenilenme zamanını İngilizce yazar: "7pm" ya da "Jan 1, 2027 at 7am". Saat bu bilgisayarındır.
 * Yazılmayan gün ya da yıl, gelecekteki en yakın zamandır. Biçim değişirse `null` döner.
 */
export function readReset(text: string, now: Date): Date | null {
  const found = SHAPE.exec(text);
  if (!found) return null;
  const [, month, day, year, hour, minute, half] = found;
  const at = new Date(now);
  at.setHours((Number(hour) % 12) + (half === "pm" ? 12 : 0), Number(minute ?? 0), 0, 0);
  if (!month) {
    if (at < now) at.setDate(at.getDate() + 1);
    return at;
  }
  const index = MONTHS.indexOf(month);
  if (index < 0) return null;
  at.setFullYear(year ? Number(year) : now.getFullYear(), index, Number(day));
  if (!year && at < now) at.setFullYear(at.getFullYear() + 1);
  return at;
}

/** Sınırın yenileneceği an, okunur biçimde: "bugün 18:36". Program bildirmediyse boş. */
export function renewal(limit: Limit, now: Date, t: Texts): string | null {
  const text = limit.resets_text;
  const at = limit.resets_at !== null ? new Date(limit.resets_at * 1000) : text !== null ? readReset(text, now) : null;
  if (!at) return text;
  if (at.toDateString() === now.toDateString())
    return t.account.today(new Intl.DateTimeFormat(t.locale, { timeStyle: "short" }).format(at));
  return new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "long", hour: "2-digit", minute: "2-digit" }).format(at);
}

/** İşi durduran sınır: dolmuş olanlardan en geç açılanı. Hiçbiri dolu görünmüyorsa `undefined`. */
export function blocking(limits: Limit[]): Limit | undefined {
  const full = limits.filter((limit) => limit.used_percent >= 100);
  return full.sort((a, b) => (b.minutes ?? 0) - (a.minutes ?? 0))[0];
}
