/**
 * Elle çizilmiş simgeler. Hepsi 20'lik kare, 1.6 çizgi, düz uç: uygulama simgesindeki
 * kalın düz çizgilerin inceltilmiş hâli. Adı her zaman yanında yazdığı için ekran okuyucudan gizlidir.
 */
const PATHS = {
  /** Masa: üstünde kâğıt. */
  today: <path d="M2.5 13.5h15M4.5 13.5V17M15.5 13.5V17M6 10.5v-7h8v7M8.5 6.2h3M8.5 8.4h3" />,
  /** Harita çentikleri. */
  topics: <path d="M3 5h14M3 10h14M3 15h14M6 3v4M10.5 8v4M14 13v4" />,
  /** Çanta. */
  jobs: <path d="M2.5 6.5h15v10h-15zM7 6.5v-3h6v3M2.5 11h5.5M12 11h5.5M8 9.5h4v3H8z" />,
  /** Dallanan karar. */
  cases: <path d="M10 2.5v5M4.5 17.5v-5h11v5M10 7.5v5M7.5 2.5h5M2.5 17.5h4M13.5 17.5h4" />,
  /** Cetvel gibi yükselen çubuklar. */
  score: <path d="M2.5 17h15M5 17v-4.5M10 17V8.5M15 17V3.5" />,
  /** Ayar sürgüleri. */
  settings: <path d="M3 6h7M14 6h3M3 14h3M10 14h7M10 3.8h4v4.4h-4zM6 11.8h4v4.4H6z" />,
};

export function Icon({ name }: { name: keyof typeof PATHS }) {
  return (
    <svg className="icon" viewBox="0 0 20 20" aria-hidden="true">
      {PATHS[name]}
    </svg>
  );
}

/** Uygulama simgesinin (src-tauri/icons/icon.svg) zeminsiz hâli; çizgi rengi temadan gelir. */
export function BrandMark() {
  return (
    <svg className="brand-mark" viewBox="190 240 644 548" aria-hidden="true">
      <path d="M196 306H486M538 306H828M336 306V552a176 176 0 0 0 352 0V306" />
      <circle cx="512" cy="546" r="68" />
    </svg>
  );
}
