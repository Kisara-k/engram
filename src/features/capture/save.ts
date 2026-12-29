// What the capture window does with what it was given. A source goes the way of Add a source with
// everything chosen, so it ends in a review like any other.
import { api, type SourceChoice, type SourceFile } from "../../core/api";
import { answer, asAddress, CHOOSE_ALL_UP_TO, INSTRUCTION } from "../ingest/draft";
import { fileName } from "../ingest/files";

/** The sources one file or text holds; an error in words when it cannot be added from here. */
function holding(name: string, found: SourceFile): number[] {
  if (found.error) throw new Error(name ? `${name}: ${found.error}` : found.error);
  if (found.sources.length > CHOOSE_ALL_UP_TO)
    throw new Error(`${name} holds ${found.sources.length} conversations. Choose them in Add a source.`);
  return found.sources.map((s) => s.at);
}

/** Hands the text and files over as sources and answers with how many there are. */
export async function saveSource(text: string, files: string[]): Promise<number> {
  const sources: SourceChoice[] = [];
  const take = (file: string, ats: number[]) => sources.push(...ats.map((at) => ({ file, at })));
  for (const file of files)
    take(file, holding(fileName(file), answer(file, await api.sourcePreview([file], null, ""))));
  const address = asAddress(text);
  let page: string | null = null;
  try {
    if (address) {
      const found = await api.pageFetch(address);
      page = found.file;
      take(page ?? address, holding("", answer(page, [found])));
    } else if (text.trim()) {
      holding("", answer(null, await api.sourcePreview([], text, "")));
      take(await api.attachText("", text), [0]);
    }
    await api.requestSubmit(INSTRUCTION, [...new Set(sources.map((s) => s.file))], { sources });
  } catch (e) {
    if (page) void api.pageDiscard(page).catch(() => {});
    throw e;
  }
  return sources.length;
}
