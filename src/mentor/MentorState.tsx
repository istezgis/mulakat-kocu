import { useTexts } from "../i18n";
import { useMentor } from "./MentorContext";

/** Kenar çubuğunun altı: mentorun durumu ve bağlanma düğmesi. */
export function MentorState() {
  const t = useTexts();
  const { statuses, connected, choice, flow, open } = useMentor();
  const running = flow.at === "running";
  const state = running
    ? t.mentor.connecting
    : connected
      ? t.mentor.connected(t.mentor.names[connected])
      : choice === "off"
        ? t.mentor.off
        : statuses
          ? t.mentor.none
          : t.mentor.checking;
  return (
    <div className="mentor-state">
      <p className="mentor-label">{t.mentor.title}</p>
      <p className={connected && !running ? "mentor-now on" : "mentor-now"} role="status">
        {state}
      </p>
      {running ? (
        <button className="secondary small" onClick={() => open()}>
          {t.mentor.show}
        </button>
      ) : (
        statuses &&
        !connected && (
          <button className="secondary small" onClick={() => open()}>
            {t.mentor.connect}
          </button>
        )
      )}
    </div>
  );
}
