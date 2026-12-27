/**
 * İlan okuma sırası ve önizleme. Dosyalar sırayla okunur; biri hata verirse diğerleri sürer.
 * Onaylanana kadar hiçbir şey kaydedilmez.
 */
import { useRef, useState } from "react";
import { api, type Failure, type JobDraft, type ReadJobs, toFailure } from "../api";
import type { Texts } from "../i18n";

export type Source = { key: number; file: File } & (
  | { state: "waiting" | "reading" }
  | { state: "read"; found: number; by: ReadJobs["found_by"] }
  | { state: "failed"; failure: Failure }
);
export type Row = { key: number; source: number; draft: JobDraft; failure?: Failure };

type Added = (first: number, notes: string[]) => void;

export function usePostings(t: Texts["jobs"], onChange: () => Promise<void>, onAdded: Added) {
  const [sources, setSources] = useState<Source[]>([]);
  const [rows, setRows] = useState<Row[]>([]);
  const [saving, setSaving] = useState(false);
  const queue = useRef<{ key: number; file: File }[]>([]);
  const running = useRef(false);
  const nextKey = useRef(0);

  const settle = (next: Source) => setSources((now) => now.map((one) => (one.key === next.key ? next : one)));

  const work = async () => {
    if (running.current) return;
    running.current = true;
    for (let item = queue.current.shift(); item; item = queue.current.shift()) {
      const { key, file } = item;
      settle({ key, file, state: "reading" });
      try {
        const { jobs, found_by } = await api.readJobs(file);
        const drafts = jobs.map((draft) => ({ key: nextKey.current++, source: key, draft }));
        settle({ key, file, state: "read", found: jobs.length, by: found_by });
        setRows((now) => [...now, ...drafts]);
      } catch (error) {
        settle({ key, file, state: "failed", failure: toFailure(error) });
      }
    }
    running.current = false;
  };

  const read = (files: File[]) => {
    const added = files.map((file) => ({ key: nextKey.current++, file }));
    queue.current.push(...added);
    setSources((now) => [...now, ...added.map((one) => ({ ...one, state: "waiting" as const }))]);
    void work();
  };

  const readAgain = ({ key, file }: Source) => {
    setRows((now) => now.filter((row) => row.source !== key));
    queue.current.push({ key, file });
    settle({ key, file, state: "waiting" });
    void work();
  };

  const cancel = () => {
    // Sıradakiler hiç başlamasın; okunmakta olanı Rust durdurur ve kendi hatasıyla döner.
    for (const { key, file } of queue.current.splice(0)) {
      settle({ key, file, state: "failed", failure: { code: "cancelled", message: "" } });
    }
    void api.cancel("posting");
  };

  const confirm = async () => {
    setSaving(true);
    const kept: Row[] = [];
    const notes: string[] = [];
    let first: number | undefined;
    let added = 0;
    for (const row of rows) {
      const source = sources.find((one) => one.key === row.source);
      try {
        const id = await api.addJob(row.draft);
        first ??= id;
        added += 1;
        // Tek ilanlı belge işe bağlanır. Liste dosyası bir ilan değildir, belge sayılmaz.
        if (source?.state === "read" && source.found === 1 && source.by !== "list") {
          try {
            await api.attachDocument(id, source.file);
            notes.push(t.attached(source.file.name));
          } catch {
            notes.push(t.attachFailed(source.file.name));
          }
        }
      } catch (error) {
        kept.push({ ...row, failure: toFailure(error) });
      }
    }
    for (const source of sources) {
      const used = rows.some((row) => row.source === source.key);
      if (used && source.state === "read" && source.found > 1 && source.by !== "list") {
        notes.push(t.notAttached(source.file.name, source.found));
      }
    }
    setRows(kept);
    // Hatalı dosyalar kullanıcı bırakana kadar listede kalır.
    setSources((now) =>
      now.filter((one) => one.state !== "read" || one.found === 0 || kept.some((row) => row.source === one.key)),
    );
    setSaving(false);
    await onChange();
    if (first !== undefined && kept.length === 0) onAdded(first, [t.added(added), ...notes]);
  };

  return {
    sources,
    rows,
    saving,
    reading: sources.some((one) => one.state === "waiting" || one.state === "reading"),
    read,
    readAgain,
    cancel,
    confirm,
    change: (key: number, part: Partial<JobDraft>) =>
      setRows((now) =>
        now.map((row) => (row.key === key ? { ...row, failure: undefined, draft: { ...row.draft, ...part } } : row)),
      ),
    drop: (key: number) => setRows((now) => now.filter((row) => row.key !== key)),
    clear: () => {
      setRows([]);
      setSources([]);
    },
  };
}

export type Postings = ReturnType<typeof usePostings>;
