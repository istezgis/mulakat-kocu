/**
 * Mentorun ve açıklamaların metnini okunur bloklara ayırır: paragraf, madde, numaralı liste, kod.
 *
 * Metin yapay zekâdan gelebilir. HTML'e hiç çevrilmez; her parça React metni olarak yazılır, bu yüzden
 * içindeki `<script>` yalnızca yazı olarak görünür. Metnin kendi satırları korunur, cümleler bölünmez.
 */
import type { ReactNode } from "react";

type Block =
  | { kind: "text" | "code"; text: string }
  | { kind: "bullets"; items: string[] }
  | { kind: "numbers"; items: string[]; start: number };

const BULLET = /^\s*[-*•]\s+(.+)$/;
const NUMBER = /^\s*(\d{1,3})[.)]\s+(.+)$/;
const FENCE = /^\s*```/;

export function blocksOf(source: string): Block[] {
  const blocks: Block[] = [];
  const lines = source.replace(/\r\n?/g, "\n").trim().split("\n");
  // Boş satır yeni paragraf başlatır; bir liste ise boş satırla bölünmez.
  let fresh = true;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const last = blocks.at(-1);
    if (FENCE.test(line)) {
      const code: string[] = [];
      while (++i < lines.length && !FENCE.test(lines[i]!)) code.push(lines[i]!);
      blocks.push({ kind: "code", text: code.join("\n") });
      fresh = true;
      continue;
    }
    if (line.trim() === "") {
      fresh = true;
      continue;
    }
    const bullet = BULLET.exec(line);
    const number = NUMBER.exec(line);
    if (bullet) {
      if (last?.kind === "bullets") last.items.push(bullet[1]!);
      else blocks.push({ kind: "bullets", items: [bullet[1]!] });
    } else if (number) {
      if (last?.kind === "numbers") last.items.push(number[2]!);
      else blocks.push({ kind: "numbers", items: [number[2]!], start: Number(number[1]) });
    } else if (last?.kind === "text" && !fresh) {
      last.text += `\n${line}`;
    } else if (last && "items" in last && !fresh) {
      // Maddenin alt satırda süren kısmı.
      last.items[last.items.length - 1] += ` ${line.trim()}`;
    } else {
      blocks.push({ kind: "text", text: line.replace(/^#{1,6}\s+/, "") });
    }
    fresh = false;
  }
  return blocks;
}

/** Satır içi `kod` ve **vurgu**. Eşi olmayan işaret olduğu gibi yazılır. */
export function inline(text: string): ReactNode[] {
  return text.split(/(`[^`\n]+`|\*\*[^*\n]+\*\*)/).map((part, index) => {
    if (index % 2 === 0) return part;
    return part.startsWith("`") ? (
      <code key={index}>{part.slice(1, -1)}</code>
    ) : (
      <strong key={index}>{part.slice(2, -2)}</strong>
    );
  });
}

export function Prose({ text }: { text: string }) {
  return (
    <div className="rich">
      {blocksOf(text).map((block, index) => {
        switch (block.kind) {
          case "text":
            return <p key={index}>{inline(block.text)}</p>;
          case "code":
            return (
              <pre key={index} tabIndex={0}>
                {block.text}
              </pre>
            );
          case "bullets":
            return <ul key={index}>{items(block.items)}</ul>;
          case "numbers":
            return (
              <ol key={index} start={block.start}>
                {items(block.items)}
              </ol>
            );
        }
      })}
    </div>
  );
}

const items = (all: string[]) => all.map((item, index) => <li key={index}>{inline(item)}</li>);
