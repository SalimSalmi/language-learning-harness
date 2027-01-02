import type { Span } from "@/bindings";

/** A run of text: clickable when it has lemmas to look up. */
export type Piece = { text: string; lemmas?: string[] };

/** Splits `text` at its spans (UTF-16 offsets, as JS strings index). Spans with nothing to look up stay plain. */
export function pieces(text: string, spans: Span[]): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const s of spans) {
    if (s.start > at) out.push({ text: text.slice(at, s.start) });
    out.push(s.lemmas.length ? { text: text.slice(s.start, s.end), lemmas: s.lemmas } : { text: text.slice(s.start, s.end) });
    at = s.end;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}

/** `text` split around the first occurrence of `mistake`, or all of it as the mistake when it isn't found. */
export function around(text: string, mistake: string): [string, string, string] {
  const at = mistake ? text.indexOf(mistake) : -1;
  return at < 0 ? ["", text, ""] : [text.slice(0, at), mistake, text.slice(at + mistake.length)];
}
