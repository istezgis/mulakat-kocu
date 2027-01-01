/**
 * Ders şemaları. Anlatılan parça sarıyla işaretlenir; ders ekranında sarı yalnızca bu işi yapar.
 * Parça `aria-current` da taşır, işaret yalnızca renkten ibaret kalmaz.
 */
import type { Visual as Shape, VisualPart } from "../api";
import { useTexts } from "../i18n";
import { inline } from "../Prose";

type Props = { shape: Shape; on: string | null };

export function Visual({ shape, on }: Props) {
  const mark = (id: string) => (id === on ? { "data-on": true, "aria-current": "true" as const } : {});
  const part = ({ id, t, s }: VisualPart) => (
    <li key={id} className="v-part" {...mark(id)}>
      <strong>{inline(t)}</strong>
      {s && <span>{inline(s)}</span>}
    </li>
  );
  switch (shape.kind) {
    case "flow":
      return (
        <div className="v-flow">
          {shape.rows.map((row, index) => (
            <ol key={index}>{row.map(part)}</ol>
          ))}
          {shape.back && <p className="v-back">{inline(shape.back)}</p>}
        </div>
      );
    case "layers":
      return <ol className="v-layers">{shape.items.map(part)}</ol>;
    case "compare":
      return (
        <ul className="v-compare">
          {shape.columns.map((column) => (
            <li key={column.id} className="v-part" {...mark(column.id)}>
              <strong>{inline(column.t)}</strong>
              <ul>
                {column.items.map((item) => (
                  <li key={item}>{inline(item)}</li>
                ))}
              </ul>
            </li>
          ))}
        </ul>
      );
    case "bars":
      return <Bars shape={shape} mark={mark} />;
    case "code":
      return <Code shape={shape} on={on} />;
    case "table":
      return (
        <div className="v-table">
          <table>
            <thead>
              <tr>
                {shape.head.map((cell) => (
                  <th key={cell} scope="col">
                    {inline(cell)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {shape.rows.map((row) => (
                <tr key={row.id} {...mark(row.id)}>
                  {row.cells.map((cell, index) => (
                    <td key={index}>{inline(cell)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    case "curve":
      return <Curve shape={shape} on={on} mark={mark} />;
  }
}

type Mark = (id: string) => object;

function Bars({ shape, mark }: { shape: Extract<Shape, { kind: "bars" }>; mark: Mark }) {
  const t = useTexts();
  const most = Math.max(...shape.bars.map((bar) => Math.abs(bar.v)));
  const number = new Intl.NumberFormat(t.locale, { maximumFractionDigits: 2 });
  return (
    <figure className="v-bars">
      <figcaption className="muted">{inline(shape.unit)}</figcaption>
      <ul>
        {shape.bars.map((bar) => (
          <li key={bar.id} {...mark(bar.id)}>
            <span>{inline(bar.t)}</span>
            <span className="v-track" aria-hidden="true">
              <span className={bar.v < 0 ? "minus" : undefined} style={{ width: `${(Math.abs(bar.v) / most) * 100}%` }} />
            </span>
            <strong>{number.format(bar.v)}</strong>
          </li>
        ))}
      </ul>
    </figure>
  );
}

function Code({ shape, on }: { shape: Extract<Shape, { kind: "code" }>; on: string | null }) {
  const [from, to] = (on && shape.marks[on]) || [0, -1];
  return (
    <pre className="v-code" tabIndex={0}>
      {shape.code.split("\n").map((line, index) => (
        <span key={index} data-on={index + 1 >= from && index + 1 <= to ? true : undefined}>
          {line || " "}
          {"\n"}
        </span>
      ))}
    </pre>
  );
}

const WIDE = 600;
const TALL = 240;
/** Çizgiler renkle değil biçimle ayrılır: düz, kesik, noktalı. */
const DASHES = [undefined, "10 7", "2 7"];

function Curve({ shape, on, mark }: { shape: Extract<Shape, { kind: "curve" }>; on: string | null; mark: Mark }) {
  const path = (points: [number, number][]) =>
    points.map(([x, y]) => `${(x / 100) * WIDE},${TALL - (y / 100) * TALL}`).join(" ");
  // İşaretli çizgi en üstte kalsın.
  const order = [...shape.lines].sort((a, b) => Number(a.id === on) - Number(b.id === on));
  return (
    <figure className="v-curve">
      <figcaption className="muted">{inline(shape.y)}</figcaption>
      <svg viewBox={`-8 -8 ${WIDE + 16} ${TALL + 16}`} preserveAspectRatio="none" aria-hidden="true">
        {order.map((line) => (
          <g key={line.id}>
            {line.id === on && <polyline className="v-glow" points={path(line.points)} />}
            <polyline points={path(line.points)} strokeDasharray={DASHES[shape.lines.indexOf(line) % DASHES.length]} />
          </g>
        ))}
      </svg>
      <p className="muted v-axis">{inline(shape.x)}</p>
      <ul>
        {shape.lines.map((line, index) => (
          <li key={line.id} {...mark(line.id)}>
            <svg viewBox="0 0 36 6" aria-hidden="true">
              <line x1="2" y1="3" x2="34" y2="3" strokeDasharray={DASHES[index % DASHES.length]} />
            </svg>
            {inline(line.t)}
          </li>
        ))}
      </ul>
    </figure>
  );
}
