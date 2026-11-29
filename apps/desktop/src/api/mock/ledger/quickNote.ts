/**
 * Mirror of `import/quick_note.rs` (docs/inbox.md): a .txt with one expense per line,
 * `2026-11-29;12,50;padaria` or `12,50 padaria`, optional `#tag` and `@account`, `+` for income.
 */
import type { QuickNoteUnread } from '@/api/generated/QuickNoteUnread';

export interface NoteLine {
  line: number;
  text: string;
  date: string;
  amount: number;
  description: string;
  tags: string[];
  account: string | null;
}

const pad = (n: number) => String(n).padStart(2, '0');

function validDate(y: number, m: number, d: number): string | null {
  const dt = new Date(Date.UTC(y, m - 1, d));
  if (dt.getUTCFullYear() !== y || dt.getUTCMonth() !== m - 1 || dt.getUTCDate() !== d) return null;
  return `${y}-${pad(m)}-${pad(d)}`;
}

function parseDay(s: string, base: string): string | null {
  const iso = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  if (iso) return validDate(Number(iso[1]), Number(iso[2]), Number(iso[3]));
  const br = /^(\d{1,2})\/(\d{1,2})(?:\/(\d{2}|\d{4}))?$/.exec(s);
  if (!br) return null;
  const y = br[3]
    ? br[3].length === 2
      ? 2000 + Number(br[3])
      : Number(br[3])
    : Number(base.slice(0, 4));
  return validDate(y, Number(br[2]), Number(br[1]));
}

const dateLike = (s: string) =>
  /^\d{4}-\d{2}-\d{2}$/.test(s) || (/^[\d/]+$/.test(s) && s.includes('/'));

/** Cents (absolute) and whether a `+` came before the number. */
function parseMoney(raw: string): [number, boolean] | null {
  let s = raw.trim().replace(/^[€£]+|[€£]+$/g, '');
  if (!/\d/.test(s)) return null;
  const plus = s.startsWith('+');
  s = s.replace(/^[+\-−]/, '').replace(/^(R\$|US\$|\$)/, '');
  if (!/^[\d.,]+$/.test(s)) return null;
  let int: string;
  let frac = '';
  const comma = s.lastIndexOf(',');
  if (comma >= 0) {
    int = s.slice(0, comma).replace(/\./g, '');
    frac = s.slice(comma + 1);
  } else {
    const dot = s.lastIndexOf('.');
    const f = dot >= 0 ? s.slice(dot + 1) : '';
    if (dot >= 0 && s.split('.').length === 2 && f.length <= 2) {
      int = s.slice(0, dot);
      frac = f;
    } else int = s.replace(/\./g, '');
  }
  if (!/^\d*$/.test(int) || !/^\d*$/.test(frac) || frac.length > 2 || (!int && !frac)) return null;
  return [Number(int || '0') * 100 + Number(frac.padEnd(2, '0') || '0'), plus];
}

function parseLine(s: string, base: string): NoteLine | string {
  let rest = s;
  let income = false;
  if (rest.startsWith('+')) {
    income = true;
    rest = rest.slice(1).trimStart();
  }
  rest = rest.replace(/(R\$|US\$|\$|€|£) /g, '$1');
  let date: string | null = null;
  let amount: [number, boolean] | null = null;
  let words: string[];
  if (/[;\t]/.test(rest)) {
    const parts = rest.split(/[;\t]/).map((p) => p.trim());
    if (parts[0] !== undefined && dateLike(parts[0])) {
      date = parseDay(parts[0], base);
      if (!date) return `data que não existe ou improvável: ${parts[0]}`;
      parts.shift();
    }
    if (parts[0] !== undefined) {
      amount = parseMoney(parts[0]);
      if (amount) parts.shift();
    }
    words = parts.flatMap((p) => p.split(/\s+/)).filter(Boolean);
    if (!amount && words.length) {
      amount = parseMoney(words[words.length - 1]!);
      if (amount) words.pop();
    }
  } else {
    const tokens = rest.split(/\s+/).filter(Boolean);
    if (tokens.length > 1 && dateLike(tokens[0]!)) {
      date = parseDay(tokens[0]!, base);
      if (!date) return `data que não existe ou improvável: ${tokens[0]}`;
      tokens.shift();
    }
    amount = tokens[0] ? parseMoney(tokens[0]) : null;
    if (amount) tokens.shift();
    else if (tokens.length > 1) {
      amount = parseMoney(tokens[tokens.length - 1]!);
      if (amount) tokens.pop();
    }
    words = tokens;
  }
  if (!amount) return 'sem valor (escreva, por exemplo, 12,50 padaria)';
  if (amount[0] === 0) return 'valor zero';
  const tags: string[] = [];
  let account: string | null = null;
  const desc: string[] = [];
  for (const w of words) {
    if (w.startsWith('#') && w.length > 1) {
      if (!tags.some((t) => t.toLowerCase() === w.slice(1).toLowerCase())) tags.push(w.slice(1));
    } else if (w.startsWith('@') && w.length > 1) account = w.slice(1);
    else desc.push(w);
  }
  if (!desc.length) return 'sem descrição (escreva o que foi, depois do valor)';
  const d = date ?? base;
  const year = Number(d.slice(0, 4));
  if (year < 1900 || year > Number(base.slice(0, 4)) + 10)
    return `data que não existe ou improvável: ${d}`;
  return {
    line: 0,
    text: s,
    date: d,
    amount: income || amount[1] ? amount[0] : -amount[0],
    description: desc.join(' '),
    tags,
    account,
  };
}

export function parseNote(
  text: string,
  base: string,
): { lines: NoteLine[]; unread: QuickNoteUnread[] } {
  const lines: NoteLine[] = [];
  const unread: QuickNoteUnread[] = [];
  text.split(/\r?\n/).forEach((raw, i) => {
    const s = raw.replace(/^﻿/, '').trim();
    if (!s) return;
    const r = parseLine(s, base);
    if (typeof r === 'string') unread.push({ line: i + 1, text: s, reason: r });
    else lines.push({ ...r, line: i + 1 });
  });
  return { lines, unread };
}

/** Same rule as `sniff_note`: a .txt whose read lines are at least as many as the unread ones. */
export function sniffNote(filename: string, text: string, today: string): number | null {
  if (!filename.toLowerCase().endsWith('.txt') || text.includes('\u0000')) return null;
  const p = parseNote(text, today);
  return p.lines.length > 0 && p.lines.length >= p.unread.length ? p.lines.length : null;
}
