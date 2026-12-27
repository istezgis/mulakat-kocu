import { useState } from "react";
import { type Failure, toFailure } from "../api";
import { ErrorNote } from "../ErrorNote";
import { APP_NAME } from "../app-name";
import { useTexts } from "../i18n";
import { BrandMark } from "../icons";
import { Connect } from "../mentor/Connect";
import { useMentor } from "../mentor/MentorContext";

/** İlk açılış: mentor seçimi. Kurulum ve giriş aynı ekranda adım adım sürer. */
export function Setup({ onSkip }: { onSkip: () => Promise<void> }) {
  const t = useTexts();
  const { flow } = useMentor();
  const [failure, setFailure] = useState<Failure>();
  const skip = () => {
    setFailure(undefined);
    onSkip().catch((error: unknown) => setFailure(toFailure(error)));
  };
  return (
    <div className="setup">
      <header>
        <p className="brand">
          <BrandMark />
          <span>{APP_NAME}</span>
        </p>
        <h1>{t.setup.title}</h1>
        <p>{t.setup.intro}</p>
      </header>
      <main>
        <Connect />
        <div className="setup-skip">
          <button className="secondary" disabled={flow.at === "running"} onClick={skip}>
            {t.setup.without}
          </button>
          <p className="muted">{t.setup.withoutHint}</p>
        </div>
        {failure && <ErrorNote failure={failure} onRetry={skip} />}
      </main>
    </div>
  );
}
