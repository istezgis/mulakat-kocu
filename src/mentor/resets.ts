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
