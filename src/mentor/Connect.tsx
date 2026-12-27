/** Bağlanma bileşeni: ilk ekranda, Ayarlar'da ve pencerede aynısı kullanılır. */
import { useId, useState } from "react";
import { api, type Failure, type MentorStatus, type Provider, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { useTexts } from "../i18n";
import { Busy } from "../ui";
import { type Flow, useMentor } from "./MentorContext";

const PROVIDERS: Provider[] = ["claude", "chatgpt"];

export function Connect() {
  const t = useTexts();
  const { statuses, checkFailure, recheck, connected, flow, begin, use } = useMentor();
  return (
    <div className="connect">
      <ul className="providers">
        {PROVIDERS.map((provider) => {
          const status = statuses?.find((one) => one.provider === provider);
          const mine = flow.at !== "idle" && flow.provider === provider;
          return (
            <li key={provider} className={mine ? "open" : undefined}>
              <div className="provider">
                <h3>{t.mentor.names[provider]}</h3>
                <p className={status?.signed_in ? "good" : "muted"}>
                  {statuses ? describe(status, t.mentor) : t.mentor.checking}
                </p>
                {status?.signed_in && !connected && (
                  <button className="primary" onClick={() => use(provider)}>
                    {t.mentor.use(t.mentor.names[provider])}
                  </button>
                )}
                {statuses && !status?.signed_in && !(mine && flow.at !== "failed") && (
                  <button
                    className="primary"
                    aria-label={t.mentor.connectTo(t.mentor.names[provider])}
                    disabled={flow.at === "running"}
                    onClick={() => begin(provider)}
                  >
                    {t.mentor.connect}
                  </button>
                )}
              </div>
              {mine && <FlowStep flow={flow} />}
            </li>
          );
        })}
      </ul>
      {checkFailure && <ErrorNote failure={checkFailure} onRetry={() => void recheck()} />}
      <p className="muted">{t.mentor.noPassword}</p>
    </div>
  );
}

type MentorTexts = ReturnType<typeof useTexts>["mentor"];

function describe(status: MentorStatus | undefined, t: MentorTexts) {
  if (status?.signed_in) return t.ready(status.method);
  return status?.installed ? t.signIn : t.install;
}

function FlowStep({ flow }: { flow: Exclude<Flow, { at: "idle" }> }) {
  const t = useTexts();
  const { begin } = useMentor();
  if (flow.at === "confirm") return <ConfirmInstall flow={flow} />;
  if (flow.at === "running") return <Running flow={flow} />;
  if (flow.failure.code === "cancelled") {
    return (
      <p className="flow muted" role="status">
        {t.mentor.cancelled}
      </p>
    );
  }
  return (
    <div className="flow">
      <ErrorNote failure={flow.failure} onRetry={() => begin(flow.provider)} />
    </div>
  );
}

function ConfirmInstall({ flow }: { flow: Extract<Flow, { at: "confirm" }> }) {
  const t = useTexts();
  const { install, dismiss, begin } = useMentor();
  if (flow.failure) {
    return (
      <div className="flow">
        <ErrorNote failure={flow.failure} onRetry={() => begin(flow.provider)} />
      </div>
    );
  }
  if (!flow.info) {
    return (
      <div className="flow">
        <Busy>{t.mentor.lookingUp}</Busy>
      </div>
    );
  }
  return (
    <div className="flow" role="group" aria-label={t.mentor.confirmTitle(flow.info.program)}>
      <h4>{t.mentor.confirmTitle(flow.info.program)}</h4>
      <dl className="facts">
        <dt>{t.mentor.publisher}</dt>
        <dd>{flow.info.publisher}</dd>
        <dt>{t.mentor.source}</dt>
        <dd className="breakable">{flow.info.source}</dd>
      </dl>
      <p className="muted">{t.mentor.confirmHint}</p>
      {flow.provider === "chatgpt" && <p className="muted">{t.mentor.confirmPath}</p>}
      <div className="row">
        <button className="primary" onClick={install}>
          {t.mentor.confirm}
        </button>
        <button className="secondary" onClick={dismiss}>
          {t.common.cancel}
        </button>
      </div>
    </div>
  );
}

function Running({ flow }: { flow: Extract<Flow, { at: "running" }> }) {
  const t = useTexts();
  const { cancel } = useMentor();
  const names = flow.install ? (["installing", "opening", "waiting"] as const) : (["opening", "waiting"] as const);
  const now = flow.step?.step ?? names[0];
  const place = (names as readonly string[]).indexOf(now);
  return (
    <div className="flow">
      <ol className="connect-steps">
        {names.map((name, index) => (
          <li
            key={name}
            className={index < place ? "done" : index === place ? "now" : undefined}
            aria-current={index === place ? "step" : undefined}
          >
            {t.mentor.steps[name]}
          </li>
        ))}
      </ol>
      {flow.step?.step === "waiting" && <Waiting page={flow.step.page} code={flow.step.code} />}
      <Busy onCancel={cancel}>{now === "waiting" ? t.mentor.waiting : t.mentor.steps[now]}</Busy>
    </div>
  );
}

function Waiting({ page, code }: { page: boolean; code: boolean }) {
  const t = useTexts();
  const id = useId();
  const [text, setText] = useState("");
  const [sent, setSent] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const run = async (work: () => Promise<void>) => {
    setFailure(undefined);
    try {
      await work();
    } catch (error) {
      setFailure(toFailure(error));
    }
  };
  return (
    <>
      <p>{t.mentor.waitingHint}</p>
      {page && (
        <p>
          {t.mentor.pageClosed}{" "}
          <button className="quiet" onClick={() => void run(api.openConnectPage)}>
            {t.mentor.openPage}
          </button>
        </p>
      )}
      {code && (
        <form
          className="code-form"
          onSubmit={(event) => {
            event.preventDefault();
            void run(async () => {
              await api.sendConnectCode(text.trim());
              setSent(true);
            });
          }}
        >
          <label htmlFor={id}>{t.mentor.codeLabel}</label>
          <div className="joined">
            <input
              id={id}
              type="text"
              autoComplete="off"
              spellCheck={false}
              value={text}
              onChange={(event) => {
                setText(event.target.value);
                setSent(false);
              }}
            />
            <button className="secondary" disabled={text.trim() === "" || sent}>
              {t.mentor.sendCode}
            </button>
          </div>
          {sent && (
            <p className="muted" role="status">
              {t.mentor.codeSent}
            </p>
          )}
        </form>
      )}
      {failure && <ErrorNote failure={failure} />}
    </>
  );
}
