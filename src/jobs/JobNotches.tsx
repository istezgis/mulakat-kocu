import type { RequirementRow } from "../api";
import { areaOf } from "../areas";

/** İşin şartları: her çentik bir şart, rengi alanı; ölçülmüş olan dolu. Skor yanında yazıyla durur. */
export function JobNotches({ rows }: { rows: RequirementRow[] }) {
  return (
    <span className="notches of-job" aria-hidden="true">
      {rows.map((row, index) => (
        <i key={index} className={`area-${areaOf(row.topic)}${row.score === null ? "" : " seen"}`} />
      ))}
    </span>
  );
}
