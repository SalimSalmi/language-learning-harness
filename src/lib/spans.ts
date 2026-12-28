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
