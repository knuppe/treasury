/**
 * "Fix once, apply always" in the import preview (docs/learned-rules.md): picking a category on
 * a row fills the other rows of the same merchant (`merchant_key`, computed by the core) that
 * still have none, and offers to remember it as a rule on commit (`learn`).
 */
import type { ImportPreview } from '@/api/generated/ImportPreview';
import type { LearnInput } from '@/api/generated/LearnInput';
import type { PreviewRow } from '@/api/generated/PreviewRow';
import type { RowOverride } from '@/api/generated/RowOverride';

/** What one category pick did to the rows of a merchant. */
export interface LearnStrip {
  key: string;
  categoryId: string;
  /** The row the person changed. */
  source: number;
  /** The other rows of the merchant that took the category. */
  filled: number[];
  /** Create the rule on commit. */
  remember: boolean;
}

export type Overrides = Map<number, RowOverride>;
export type Strips = Map<string, LearnStrip>;

/** Importable rows that take a category (not bill payments). */
export const takesCategory = (r: PreviewRow) =>
  (r.status === 'new' || r.status === 'possible_duplicate') &&
  r.kind != null &&
  r.kind !== 'card_payment' &&
  r.kind !== 'investment';

/** Income or expense, for the category picker (an incoming transfer is income). */
export const categoryKind = (r: PreviewRow) =>
  r.kind === 'income' || (r.kind === 'transfer' && (r.amount ?? 0) > 0) ? 'income' : 'expense';

/** The category the row will be written with. */
export const rowCategory = (r: PreviewRow, o: RowOverride | undefined) =>
  o?.category_id ?? r.suggested_category_id ?? null;

/** A category the person can still replace without losing a choice: none, or one that only
 * came from history (a rule's or the person's own pick stays). */
const open = (r: PreviewRow, o: RowOverride | undefined) =>
  !o?.category_id && (r.suggested_category_id == null || r.category_source === 'history');

/** Rows with a single history hint and no category yet: "Accept N suggestions". */
export const hintRows = (preview: ImportPreview, overrides: Overrides) =>
  preview.rows.filter(
    (r) =>
      takesCategory(r) &&
      r.history_hint_category_id != null &&
      rowCategory(r, overrides.get(r.index)) == null,
  );

/** Turns the history hints into overrides. */
export function acceptHints(preview: ImportPreview, overrides: Overrides): Overrides {
  const next = new Map(overrides);
  for (const r of hintRows(preview, overrides))
    setCategory(next, r.index, r.history_hint_category_id ?? undefined);
  return next;
}

function setCategory(next: Overrides, index: number, categoryId: string | undefined) {
  const cur: RowOverride = { ...(next.get(index) ?? { index }) };
  if (categoryId) cur.category_id = categoryId;
  else delete cur.category_id;
  if (Object.keys(cur).length === 1) next.delete(index);
  else next.set(index, cur);
}

/**
 * The person picked `categoryId` on row `index`: the row takes it, and so do the other rows of
 * the same merchant and direction that have no category yet (or that an earlier pick for the
 * same merchant filled). Returns the new overrides and strips.
 */
export function pickCategory(
  preview: ImportPreview,
  overrides: Overrides,
  strips: Strips,
  index: number,
  categoryId: string | null,
): { overrides: Overrides; strips: Strips } {
  const next = new Map(overrides);
  const nextStrips = new Map(strips);
  setCategory(next, index, categoryId ?? undefined);
  const row = preview.rows[index];
  const key = row?.merchant_key;
  if (!row || !key || !takesCategory(row)) return { overrides: next, strips: nextStrips };
  const previous = strips.get(key);
  if (!categoryId) {
    if (previous?.source === index) nextStrips.delete(key);
    return { overrides: next, strips: nextStrips };
  }
  const group = preview.rows.filter(
    (r) => r.merchant_key === key && takesCategory(r) && categoryKind(r) === categoryKind(row),
  );
  const filled: number[] = [];
  for (const r of group) {
    if (r.index === index) continue;
    const o = overrides.get(r.index);
    const byPrevious = previous?.filled.includes(r.index) && o?.category_id === previous.categoryId;
    if (open(r, o) || byPrevious) {
      setCategory(next, r.index, categoryId);
      filled.push(r.index);
    }
  }
  nextStrips.set(key, {
    key,
    categoryId,
    source: index,
    filled,
    remember: previous?.remember ?? group.length >= 2,
  });
  return { overrides: next, strips: nextStrips };
}

/** "Undo" on a strip: the filled rows lose the category again and the strip goes away. */
export function undoStrip(
  overrides: Overrides,
  strips: Strips,
  key: string,
): { overrides: Overrides; strips: Strips } {
  const strip = strips.get(key);
  const next = new Map(overrides);
  const nextStrips = new Map(strips);
  nextStrips.delete(key);
  if (strip)
    for (const i of strip.filled)
      if (next.get(i)?.category_id === strip.categoryId) setCategory(next, i, undefined);
  return { overrides: next, strips: nextStrips };
}

/** The `learn` entries of the commit: one per remembered merchant, from a row being written. */
export function learnEntries(strips: Strips, willImport: (index: number) => boolean): LearnInput[] {
  const out: LearnInput[] = [];
  for (const s of strips.values()) {
    if (!s.remember) continue;
    const index = [s.source, ...s.filled].find(willImport);
    if (index != null) out.push({ index, category_id: s.categoryId });
  }
  return out;
}
