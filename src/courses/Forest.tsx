/** Sertifikanın orman manzarası. Ağaçlar hesapla çizilir; her sertifikanın ormanı ayrıdır ve hep aynı çıkar. */
import { useMemo } from "react";

const WIDTH = 1000;
/** Belgenin oranıyla aynı: 297 / 209. */
const HEIGHT = 703.7;

/** Uzaktan yakına sırtlar: yer, dalga, ağaç boyu, ağaç aralığı. */
const RIDGES = [
  { ground: 558, wave: 15, tree: 34, gap: 11 },
  { ground: 580, wave: 14, tree: 52, gap: 16 },
  { ground: 601, wave: 11, tree: 74, gap: 26 },
  { ground: 622, wave: 7, tree: 98, gap: 44 },
];

const round = (value: number) => Number(value.toFixed(1));

/** Tohumu aynı olan hep aynı sayıları verir. */
function randomOf(text: string) {
  let state = [...text].reduce((sum, letter) => Math.imul(sum ^ letter.charCodeAt(0), 16777619), 2166136261);
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

/** Çam: dal uçları aşağı sarkar, iki yanı birbirinin aynısı değildir. */
function pine(x: number, ground: number, height: number, random: () => number) {
  const half = height * (0.15 + random() * 0.09);
  const tiers = Math.max(4, Math.round(height / 11 + random() * 2));
  const top = ground - height;
  const foot = height * 0.93;
  const side = (way: number) => {
    const points: string[] = [];
    for (let tier = 1; tier <= tiers; tier += 1) {
      const part = tier / tiers;
      const reach = half * part ** 0.85 * (0.78 + random() * 0.36);
      const y = top + foot * part;
      points.push(`${round(x + way * reach)} ${round(y)}`);
      if (tier < tiers) points.push(`${round(x + way * reach * 0.42)} ${round(y - height * 0.012)}`);
    }
    return points;
  };
  const trunk = Math.max(0.7, height * 0.018);
  const right = side(1);
  const left = side(-1).reverse();
  return `M${round(x)} ${round(top)}L${right.join("L")}L${round(x + trunk)} ${round(top + foot)}V${round(ground + 6)}H${round(x - trunk)}V${round(top + foot)}L${left.join("L")}z`;
}

function landscape(seed: string) {
  const random = randomOf(seed);
  const sun = 640 + random() * 190;
  const ridges = RIDGES.map(({ ground, wave, tree, gap }, place) => {
    const phase = random() * 6.28;
    const line = (x: number) => ground + wave * Math.sin(x / 170 + phase) + wave * 0.35 * Math.sin(x / 61 + phase * 2);
    let path = `M0 ${HEIGHT}`;
    for (let x = 0; x <= WIDTH; x += 20) path += `L${x} ${round(line(x))}`;
    path += `V${HEIGHT}z`;
    for (let x = -10; x < WIDTH + 10; x += gap * (0.45 + random() * 0.95)) {
      // Ağaçlar kümelenir, aralarında açıklık kalır. Güneşin önündeki uzak sırt boştur.
      const crowd = 0.5 + 0.32 * Math.sin(x / (38 + place * 24) + phase * 3) + 0.24 * Math.sin(x / 23 + phase);
      const size = tree * (0.42 + 0.58 * Math.min(1, Math.max(0, crowd))) * (0.75 + random() * 0.4);
      const clear = place < 2 && Math.abs(x - sun) < 52 - place * 12;
      // Uzaktakilerin gövdesi görünmez; dalları toprağa değer.
      if (crowd > 0.22 && !clear) path += pine(x, line(x) + (place < 3 ? size * 0.07 : 2), size, random);
    }
    return path;
  });
  return { sun: round(sun), ridges };
}

export function Forest({ seed }: { seed: string }) {
  const { sun, ridges } = useMemo(() => landscape(seed), [seed]);
  return (
    <svg className="certificate-forest" viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="xMidYMax slice" aria-hidden="true">
      <circle cx={sun} cy="532" r="36" />
      {ridges.map((path, place) => (
        <path key={place} d={path} />
      ))}
    </svg>
  );
}
