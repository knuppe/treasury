/**
 * Mirror of the old repeats in `transactions::duplicates` (docs/import-matching.md): the same
 * expense noted by hand and imported in the same account. Same match as the import's
 * `manual_match` (same amount only), the same plans per side and the same resolution (the noted
 * one adopts the bank data with `adoptManual`). The mock store has no link tables (receipts,
 * payslips…), so `links` never shows up here.
 */
import type { NotedRepeat } from '@/api/generated/NotedRepeat';
import type { RepeatChoice } from '@/api/generated/RepeatChoice';
import type { RepeatField } from '@/api/generated/RepeatField';
import type { RepeatPlan } from '@/api/generated/RepeatPlan';

import { onMockReset, registerMockHandlers } from '../mockRegistry';
import { adoptManual } from './import';
import { guarded } from './ledger/boot';
import { deleteRows, txnView } from './ledger/domain';
import { type TxnRow, find, newId, patch, put, rows, write } from './ledger/store';
import { fold, similarity } from './ledger/text';

let ignored = new Set<string>();
onMockReset(() => {
  ignored = new Set();
});

const days = (a: string, b: string) => (Date.parse(a) - Date.parse(b)) / 86_400_000;

/** Hand-noted, as `manual_match` counts it. */
const isNoted = (t: TxnRow) =>
  t.status !== 'planned' &&
  !t.import_id &&
  !t.external_id &&
  !t.installment_plan_id &&
  (t.kind === 'expense' || t.kind === 'income' || (t.kind === 'transfer' && !t.transfer_id));

/** (noted, imported) pairs, one to one, oldest bank date first. */
export function repeatPairs(): [TxnRow, TxnRow][] {
  const all = rows('txn');
  const imported = all
    .filter(
      (i) =>
        i.import_id &&
        i.status !== 'planned' &&
        i.amount !== 0 &&
        !i.installment_plan_id &&
        ['expense', 'income', 'transfer', 'investment'].includes(i.kind),
    )
    .sort(
      (a, b) =>
        a.date.localeCompare(b.date) ||
        a.created_at.localeCompare(b.created_at) ||
        a.id.localeCompare(b.id),
    );
  const taken = new Set<string>();
  const out: [TxnRow, TxnRow][] = [];
  for (const i of imported) {
    const found = all
      .filter(
        (t) =>
          t.id !== i.id &&
          t.account_id === i.account_id &&
          t.amount === i.amount &&
          isNoted(t) &&
          days(i.date, t.date) >= -3 &&
          days(i.date, t.date) <= 5 &&
          !taken.has(t.id) &&
          !ignored.has(`${t.id}|${i.id}`),
      )
      .sort(
        (a, b) =>
          Math.abs(days(i.date, a.date)) - Math.abs(days(i.date, b.date)) ||
          similarity(b.description, i.description) - similarity(a.description, i.description) ||
          a.id.localeCompare(b.id),
      );
    const c = found[0];
    if (!c) continue;
    taken.add(c.id);
    out.push([c, i]);
  }
  return out;
}

const splitsOf = (id: string) =>
  rows('txn_split')
    .filter((s) => s.txn_id === id)
    .map((s) => `${s.category_id ?? ''}|${s.member_id ?? ''}|${s.amount}`)
    .sort()
    .join(';');
const tagsOf = (id: string) => rows('txn_tag').filter((t) => t.txn_id === id);
const attachmentsOf = (id: string) => rows('attachment').filter((a) => a.txn_id === id);

/** Mirror of `plan`: what `keep` takes from `gone`, and what would be lost. */
function plan(keep: TxnRow, gone: TxnRow): RepeatPlan {
  const carries: RepeatField[] = [];
  const loses: RepeatField[] = [];
  if (keep.kind !== gone.kind) loses.push('kind');
  if (gone.transfer_id) loses.push('transfer');
  const ks = splitsOf(keep.id);
  const gs = splitsOf(gone.id);
  if (!ks && gs) (keep.category_id ? loses : carries).push('splits');
  else if (ks && gs && ks !== gs) loses.push('splits');
  if (gone.category_id) {
    if (ks && !gs) loses.push('category');
    else if (!keep.category_id && !gs) carries.push('category');
    else if (keep.category_id && keep.category_id !== gone.category_id) loses.push('category');
  }
  const kt = new Set(tagsOf(keep.id).map((t) => t.tag_id));
  if (tagsOf(gone.id).some((t) => !kt.has(t.tag_id))) carries.push('tags');
  if (attachmentsOf(gone.id).length) carries.push('attachments');
  if (gone.project_id) {
    if (!keep.project_id) carries.push('project');
    else if (keep.project_id !== gone.project_id) loses.push('project');
  }
  if (gone.member_id) {
    if (!keep.member_id) carries.push('member');
    else if (keep.member_id !== gone.member_id && gone.member_origin === 'manual')
      loses.push('member');
  }
  if (fold(keep.description) !== fold(gone.description)) carries.push('description');
  const order: RepeatField[] = [
    'category',
    'splits',
    'tags',
    'attachments',
    'links',
    'project',
    'member',
    'description',
    'transfer',
    'kind',
  ];
  const sort = (l: RepeatField[]) => l.sort((a, b) => order.indexOf(a) - order.indexOf(b));
  return { carries: sort(carries), loses: sort(loses) };
}

function suggestion(n: RepeatPlan, i: RepeatPlan): Pick<NotedRepeat, 'keep' | 'checked'> {
  if (!n.loses.length) return { keep: 'noted', checked: true };
  if (!i.loses.length) return { keep: 'imported', checked: true };
  return { keep: 'noted', checked: false };
}

export function notedRepeats(): NotedRepeat[] {
  return repeatPairs()
    .map(([n, i]) => {
      const keep_noted = plan(n, i);
      const keep_imported = plan(i, n);
      return {
        noted: txnView(n.id),
        imported: txnView(i.id),
        keep_noted,
        keep_imported,
        ...suggestion(keep_noted, keep_imported),
      };
    })
    .sort((x, y) => y.imported.date.localeCompare(x.imported.date));
}

function joinNotes(parts: (string | null | undefined)[]): string | null {
  const all: string[] = [];
  for (const p of parts)
    for (const piece of (p ?? '').split(' · ').map((x) => x.trim()))
      if (piece && !all.includes(piece)) all.push(piece);
  return all.length ? all.join(' · ') : null;
}

/** Mirror of `carry`. */
function carry(keep: TxnRow, gone: TxnRow, p: RepeatPlan) {
  const kt = new Set(tagsOf(keep.id).map((t) => t.tag_id));
  for (const t of tagsOf(gone.id))
    if (!kt.has(t.tag_id)) put('txn_tag', { id: newId(), txn_id: keep.id, tag_id: t.tag_id });
  for (const a of attachmentsOf(gone.id)) patch('attachment', a.id, { txn_id: keep.id });
  if (p.carries.includes('splits'))
    for (const s of rows('txn_split').filter((s) => s.txn_id === gone.id))
      patch('txn_split', s.id, { txn_id: keep.id });
  const described =
    p.carries.includes('description') && !gone.import_id
      ? `Anotado como: ${gone.description}`
      : null;
  patch('txn', keep.id, {
    category_id: p.carries.includes('category')
      ? (keep.category_id ?? gone.category_id)
      : keep.category_id,
    project_id: keep.project_id ?? gone.project_id ?? null,
    member_origin: !keep.member_id && gone.member_id ? gone.member_origin : keep.member_origin,
    member_id: keep.member_id ?? gone.member_id,
    payee: keep.payee ?? gone.payee,
    card_plastic_id: keep.card_plastic_id ?? gone.card_plastic_id ?? null,
    orig_currency: keep.orig_amount == null ? (gone.orig_currency ?? null) : keep.orig_currency,
    orig_amount: keep.orig_amount ?? gone.orig_amount ?? null,
    recurrence_id: keep.recurrence_id ?? gone.recurrence_id,
    notes: joinNotes([keep.notes, gone.notes, described]),
    updated_at: new Date().toISOString(),
  });
}

/** Mirror of `detach_leg`: the other side of a transfer goes back to expense or income. */
function detachLeg(row: TxnRow) {
  if (!row.transfer_id) return;
  for (const other of rows('txn').filter(
    (r) => r.transfer_id === row.transfer_id && r.id !== row.id,
  ))
    patch('txn', other.id, {
      transfer_id: null,
      kind: other.amount < 0 ? 'expense' : 'income',
    });
  patch('txn', row.id, { transfer_id: null });
}

registerMockHandlers(
  guarded({
    'transactions.noted_repeats': () => notedRepeats(),
    'transactions.ignore_repeat': (args) => {
      ignored.add(`${String(args.noted_id)}|${String(args.imported_id)}`);
      return null;
    },
    'transactions.resolve_repeats': (args) => {
      const choices = (args.pairs ?? []) as RepeatChoice[];
      if (!choices.length)
        return { resolved: 0, balance_syncs_adjusted: 0, skipped: [], change_set_id: null };
      const current = new Set(repeatPairs().map(([n, i]) => `${n.id}|${i.id}`));
      const skipped: string[] = [];
      const rec = write(`${choices.length} lançamentos repetidos resolvidos`, () => {
        let done = 0;
        for (const c of choices) {
          const noted = find('txn', c.noted_id);
          const imported = find('txn', c.imported_id);
          if (!noted || !imported || !current.has(`${c.noted_id}|${c.imported_id}`)) {
            skipped.push(c.imported_id);
            continue;
          }
          const [keep, gone] = c.keep === 'noted' ? [noted, imported] : [imported, noted];
          carry(keep, gone, plan(keep, gone));
          detachLeg(gone);
          deleteRows([find('txn', gone.id)!]);
          if (c.keep === 'noted') {
            const bank = {
              date: imported.date,
              amount: imported.amount,
              description: imported.description,
              external_id:
                imported.external_id ??
                (imported.fingerprint
                  ? `noted:${imported.account_id}:${imported.fingerprint}`
                  : null),
            };
            adoptManual(noted.id, bank, noted.account_id, imported.import_id!, null);
          }
          done += 1;
        }
        return done;
      });
      return {
        resolved: rec.value,
        balance_syncs_adjusted: 0,
        skipped,
        change_set_id: rec.value ? rec.changeSetId : null,
      };
    },
  }),
);
