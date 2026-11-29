/**
 * Mock of `quick.note` and `quick.waiting` (`import/quick_pending.rs`, docs/quick-entry.md): the
 * notes taken in the quick window with the vault locked. Same rules as the core: positive
 * amount up to the cap, a description of up to 140 characters, a plausible date, at most 100
 * notes per vault; one box per vault (id and file path); only the count comes back. With the
 * vault unlocked, the Inbox reads take each box as one quick note item (`takeLockedNotes`).
 */
import type { LockedNotesWaiting } from '../generated/LockedNotesWaiting';
import { mockActiveVault, mockFail, onMockReset, registerMockHandlers } from '../mockRegistry';
import { today } from './ledger/dates';
import { invalid } from './ledger/errors';
import { parseNote } from './ledger/quickNote';

export const MAX_NOTES = 100;
export const MAX_DESCRIPTION_CHARS = 140;
export const MAX_AMOUNT_CENTS = 10_000_000_000;

/** vault id + path → the lines of its box. */
let boxes = new Map<string, string[]>();
onMockReset(() => {
  boxes = new Map();
});

const keyOf = (id: string, path: string) => `${id}\n${path}`;

function activeKey(): string {
  const v = mockActiveVault() ?? mockFail('no_vault', 'Nenhum cofre encontrado neste computador.');
  return keyOf(v.id, v.path);
}

function clean(s: string): string {
  return s
    .replace(/;/g, ',')
    .split('')
    .map((c) => (c.charCodeAt(0) < 32 || c.charCodeAt(0) === 127 ? ' ' : c))
    .join('')
    .split(/\s+/)
    .filter(Boolean)
    .join(' ');
}

function plausible(date: string): boolean {
  const y = Number(date.slice(0, 4));
  return y >= 1900 && y <= Number(today().slice(0, 4)) + 10;
}

/** The line in the quick note format, read back with the quick note parser. */
export function lockedNoteLine(a: Record<string, unknown>): string {
  const amount = typeof a.amount === 'number' ? a.amount : NaN;
  if (!Number.isInteger(amount) || amount <= 0) invalid('digite o valor do gasto (maior que zero)');
  if (amount > MAX_AMOUNT_CENTS) invalid('valor alto demais para uma anotação: confira os zeros');
  const description = clean(typeof a.description === 'string' ? a.description : '');
  if (!description) invalid('escreva com o que foi o gasto');
  if ([...description].length > MAX_DESCRIPTION_CHARS)
    invalid(`descrição longa demais: use até ${MAX_DESCRIPTION_CHARS} caracteres`);
  const given = typeof a.date === 'string' && a.date.trim() ? a.date.trim() : null;
  const date = given ?? today();
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || !plausible(date)) invalid(`data improvável: ${date}`);
  const cents = String(amount % 100).padStart(2, '0');
  const line = `${date};${Math.floor(amount / 100)},${cents};${description}`;
  const back = parseNote(line, date);
  const [l] = back.lines;
  if (back.lines.length !== 1 || back.unread.length || l!.amount !== -amount || l!.date !== date)
    invalid('escreva com o que foi o gasto');
  return line;
}

registerMockHandlers({
  // Works with the vault locked: it never touches the vault's data.
  'quick.note': (a): LockedNotesWaiting => {
    const key = activeKey();
    const line = lockedNoteLine(a);
    const box = boxes.get(key) ?? [];
    if (box.length >= MAX_NOTES)
      invalid(
        `já há ${MAX_NOTES} anotações esperando: desbloqueie o cofre e confira as que estão lá`,
      );
    boxes.set(key, [...box, line]);
    return { waiting: box.length + 1 };
  },
  'quick.waiting': (): LockedNotesWaiting => {
    const v = mockActiveVault();
    return { waiting: v ? (boxes.get(keyOf(v.id, v.path))?.length ?? 0) : 0 };
  },
});

/** The active vault's waiting notes, taken out of the box (the Inbox stores them). */
export function takeLockedNotes(): string | null {
  const v = mockActiveVault();
  if (!v) return null;
  const key = keyOf(v.id, v.path);
  const box = boxes.get(key);
  if (!box?.length) return null;
  boxes.delete(key);
  return `${box.join('\n')}\n`;
}

/** A vault left the list: its waiting notes go with it. */
export function forgetLockedNotes(id: string, path: string): void {
  boxes.delete(keyOf(id, path));
}
