/**
 * Bir mentorun hesabı: kim bağlı, ne kaldı, TUTOD ne harcadı, çıkış.
 *
 * E-posta yalnızca burada, bellekte durur. Bilgiler panel açılınca bir kez sorulur; bu sorular
 * modele gitmez, kullanım hakkından düşmez.
 */
import { useState } from "react";
import { api, type Account, type Failure, type Limit, type Provider, toFailure, type UsageRow } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { useLoad } from "../load";
import { Busy, Choice, Confirm } from "../ui";
import { useMentor } from "./MentorContext";
import { readReset } from "./resets";

export function AccountPanel({ provider }: { provider: Provider }) {
  const t = useTexts();
  const { signedOut } = useMentor();
  const name = t.mentor.names[provider];
  const account = useLoad(async () => ({ ...(await api.mentorAccount(provider)), readAt: new Date() }), provider);
  const [checking, setChecking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [failure, setFailure] = useState<Failure>();

  const refresh = async () => {
    setChecking(true);
    await account.reload();
    setChecking(false);
  };
  const run = async (work: () => Promise<void>) => {
    setFailure(undefined);
    try {
      await work();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };
  const signOut = async () => {
    setLeaving(true);
    await run(async () => signedOut(await api.signOut(provider)));
    setLeaving(false);
  };

  return (
    <article className="account" aria-label={name}>
      <header>
        <h3>{name}</h3>
        {account.data && <Who account={account.data} />}
        {leaving ? (
          <Busy>{t.account.leaving}</Busy>
        ) : (
          <Confirm
            label={t.account.signOut}
            name={t.account.signOutOf(name)}
            question={`${busy ? `${t.account.busy} ` : ""}${t.account.confirm(t.account.programs[provider])}`}
            className="secondary small"
            onAsk={() => void run(async () => setBusy(await api.mentorBusy()))}
            onConfirm={() => void signOut()}
          />
        )}
      </header>
      {failure && <ErrorNote failure={failure} />}

      <section>
        <h4>{t.account.left}</h4>
        {account.failure ? (
          <ErrorNote failure={account.failure} onRetry={() => void refresh()} />
        ) : !account.data || checking ? (
          <Busy>{t.account.asking(name)}</Busy>
        ) : (
          <>
            {account.data.limits.length > 0 ? (
              <ul className="limits">
                {account.data.limits.map((limit) => (
                  <LimitLine key={`${limit.minutes}-${limit.model}`} limit={limit} />
                ))}
              </ul>
            ) : (
              <p>{t.account.unknownLeft(name)}</p>
            )}
            <p className="muted">
              {account.data.limits.length > 0 && t.account.wholeAccount(clock(account.data.readAt, t.locale))}
            </p>
            <div className="row">
              <button className="quiet" onClick={() => void refresh()}>
                {t.account.refresh}
              </button>
              <button className="quiet" onClick={() => void run(() => api.openUsagePage(provider))}>
                {t.account.page(name)}
              </button>
            </div>
          </>
        )}
      </section>

      <Spent provider={provider} />
    </article>
  );
}

function Who({ account }: { account: Account }) {
  const t = useTexts();
  return (
    <p className="muted breakable">
      {account.email ?? t.account.noName}
      {account.plan && `, ${t.account.plan(planName(account.plan))}`}
    </p>
  );
}

/** "edu_plus" → "Edu plus" */
const planName = (plan: string) => plan.charAt(0).toUpperCase() + plan.slice(1).replaceAll("_", " ");
const clock = (at: Date, locale: string) => new Intl.DateTimeFormat(locale, { timeStyle: "short" }).format(at);

function LimitLine({ limit }: { limit: Limit }) {
  const t = useTexts();
  const now = new Date();
  const at =
    limit.resets_at !== null
      ? new Date(limit.resets_at * 1000)
      : limit.resets_text !== null
        ? readReset(limit.resets_text, now)
        : null;
  const today = at?.toDateString() === now.toDateString();
  const when = at
    ? today
      ? t.account.today(clock(at, t.locale))
      : new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "long", hour: "2-digit", minute: "2-digit" }).format(at)
    : limit.resets_text;
  // Sınır aşılınca program 100'den büyük sayı verebilir.
  const used = Math.min(1, Math.max(0, limit.used_percent / 100));
  return (
    <li>
      <span>
        {t.account.window(limit.minutes)}
        {limit.model && ` (${limit.model})`}
      </span>
      <strong>{t.account.remaining(t.common.percent(1 - used))}</strong>
      <span className="muted">{when && t.account.renews(when)}</span>
    </li>
  );
}

type Period = "today" | "week" | "total";

/** Yerel saatle bugünün başlangıcı ve altı gün öncesi (Unix saniyesi). */
function starts() {
  const day = new Date();
  day.setHours(0, 0, 0, 0);
  const today = day.getTime() / 1000;
  day.setDate(day.getDate() - 6);
  return { today, week: day.getTime() / 1000 };
}

function Spent({ provider }: { provider: Provider }) {
  const t = useTexts();
  const [period, setPeriod] = useState<Period>("today");
  const usage = useLoad(() => {
    const { today, week } = starts();
    return api.mentorUsage(today, week);
  });
  const number = new Intl.NumberFormat(t.locale);
  const rows = usage.data?.[period].filter((row) => row.provider === provider) ?? [];
  const sum = (key: "requests" | "failed" | "uncounted" | "input" | "cached" | "output") =>
    rows.reduce((total, row) => total + row[key], 0);
  const cells = (row: Pick<UsageRow, "requests" | "input" | "cached" | "output">) =>
    [row.requests, row.input, row.cached, row.output].map((value, index) => (
      <td key={index} className="number">
        {number.format(value)}
      </td>
    ));
  const [failed, uncounted] = [sum("failed"), sum("uncounted")];

  return (
    <section>
      <Choice<Period> label={t.account.spent} value={period} options={t.account.periods} onChange={setPeriod} />
      {usage.failure && <ErrorNote failure={usage.failure} onRetry={() => void usage.reload()} />}
      {usage.data && rows.length === 0 && <p>{t.account.nothing}</p>}
      {rows.length > 0 && (
        <table className="usage">
          <thead>
            <tr>
              <th>{t.account.columns.work}</th>
              <th className="number">{t.account.columns.requests}</th>
              <th className="number">{t.account.columns.input}</th>
              <th className="number">{t.account.columns.cached}</th>
              <th className="number">{t.account.columns.output}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.work}>
                <th>{t.account.works[row.work]}</th>
                {cells(row)}
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr>
              <th>{t.account.sum}</th>
              {cells({ requests: sum("requests"), input: sum("input"), cached: sum("cached"), output: sum("output") })}
            </tr>
          </tfoot>
        </table>
      )}
      {failed > 0 && <p className="muted">{t.account.failed(failed)}</p>}
      {uncounted > 0 && <p className="muted">{t.account.uncounted(uncounted)}</p>}
      {usage.data && (
        <p className="muted">
          {usage.data.since === null
            ? t.account.notStarted
            : t.account.since(new Intl.DateTimeFormat(t.locale, { dateStyle: "long" }).format(usage.data.since * 1000))}
        </p>
      )}
    </section>
  );
}
