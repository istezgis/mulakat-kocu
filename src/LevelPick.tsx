import type { LevelChoice } from "./api";
import { useTexts } from "./i18n";

type Props = {
  value: LevelChoice;
  disabled?: boolean;
  onChange: (level: LevelChoice) => void;
};

/** Küçük seviye seçici. Bugün'de, egzersizde ve vakada aynı dört seçenek. */
export function LevelPick({ value, disabled, onChange }: Props) {
  const t = useTexts();
  return (
    <label className="level-pick">
      {t.level.label}
      <select value={value} disabled={disabled} onChange={(event) => onChange(event.target.value as LevelChoice)}>
        <LevelOptions />
      </select>
    </label>
  );
}

/** Konunun kendi seçimi; boş değer genel seviyeyi izler. */
export function TopicLevelPick(props: { topic: string; value: LevelChoice | null; onChange: (level: LevelChoice | null) => void }) {
  const t = useTexts();
  return (
    <label className="level-pick">
      {t.level.label}
      <select
        aria-label={`${props.topic}: ${t.level.label}`}
        value={props.value ?? ""}
        onChange={(event) => props.onChange(event.target.value === "" ? null : (event.target.value as LevelChoice))}
      >
        <option value="">{t.level.general}</option>
        <LevelOptions />
      </select>
    </label>
  );
}

function LevelOptions() {
  const t = useTexts();
  return (Object.keys(t.level.names) as LevelChoice[]).map((level) => (
    <option key={level} value={level}>
      {t.level.names[level]}
    </option>
  ));
}
