import { type ReactNode, useState } from "react";

export type Column<T> = {
  key: string;
  label: string;
  /** Sıralama değeri. null her iki yönde de sonda kalır: ölçülmemiş, zayıf demek değildir. */
  value: (row: T) => number | string | null;
  show: (row: T) => ReactNode;
  text?: boolean;
  /** Dar pencerede gizlenir. */
  minor?: boolean;
};
type Order = { key: string; down: boolean };

type Props<T> = {
  label: string;
  locale: string;
  rows: T[];
  columns: Column<T>[];
  start: string;
  idOf: (row: T) => string | number;
  action: (row: T) => ReactNode;
  actionLabel: string;
};

/** Sıralanabilir tablo. Başlık gerçek düğmedir, yön `aria-sort` ile de bildirilir. */
export function SortTable<T>({ label, locale, rows, columns, start, idOf, action, actionLabel }: Props<T>) {
  const [order, setOrder] = useState<Order>({ key: start, down: false });
  const by = columns.find((column) => column.key === order.key) ?? columns[0];
  const sorted = by ? [...rows].sort((a, b) => compare(by.value(a), by.value(b), order.down, locale)) : rows;
  return (
    <div className="table-wrap">
      <table aria-label={label}>
        <thead>
          <tr>
            {columns.map((column) => {
              const active = column.key === order.key;
              return (
                <th
                  key={column.key}
                  scope="col"
                  className={classOf(column)}
                  aria-sort={active ? (order.down ? "descending" : "ascending") : "none"}
                >
                  <button onClick={() => setOrder({ key: column.key, down: active && !order.down })}>
                    {column.label}
                    {active && (
                      <svg className="sort" viewBox="0 0 8 6" aria-hidden="true">
                        <path d={order.down ? "M0 1h8L4 6z" : "M0 5h8L4 0z"} />
                      </svg>
                    )}
                  </button>
                </th>
              );
            })}
            <th scope="col">
              <span className="hidden-text">{actionLabel}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {sorted.map((row) => (
            <tr key={idOf(row)}>
              {columns.map((column, index) =>
                index === 0 ? (
                  <th key={column.key} scope="row">
                    {column.show(row)}
                  </th>
                ) : (
                  <td key={column.key} className={classOf(column)}>
                    {column.show(row)}
                  </td>
                ),
              )}
              <td>{action(row)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const classOf = <T,>(column: Column<T>) =>
  [column.text ? "" : "number", column.minor ? "minor" : ""].filter(Boolean).join(" ") || undefined;

function compare(a: number | string | null, b: number | string | null, down: boolean, locale: string): number {
  if (a === null || b === null) return Number(a === null) - Number(b === null);
  const order = typeof a === "string" ? a.localeCompare(String(b), locale) : a - Number(b);
  return down ? -order : order;
}
