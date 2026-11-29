/**
 * Mock of `import.note_preview` and `import.note_commit` (`import/quick_note.rs`,
 * docs/inbox.md): each line of the note becomes a draft with the account and category from
 * history; the commit writes ordinary manual transactions in one change set.
 */
import type { QuickNoteCommitResult } from '../generated/QuickNoteCommitResult';
import type { QuickNoteDraft } from '../generated/QuickNoteDraft';
import type { QuickNotePreview } from '../generated/QuickNotePreview';
import type { TxnSuggestion } from '../generated/TxnSuggestion';
import { extraMockHandler, mockFail, onMockReset, registerMockHandlers } from '../mockRegistry';
import { mockInboxEntry } from './import';
import { guarded } from './ledger/boot';
import { today } from './ledger/dates';
import { linkCategoryPayments } from './debt';
import { invalid } from './ledger/errors';
import { parseNote } from './ledger/quickNote';
import { rows, write } from './ledger/store';
import { fold } from './ledger/text';
import { create } from './transactions';

/** Lines written per item: line → transaction id (core: the `inbox_note:<id>` setting). */
let launched = new Map<string, Map<number, string>>();
onMockReset(() => {
  launched = new Map();
});

const call = (cmd: string, args: Record<string, unknown>) =>
  (extraMockHandler(cmd) ?? mockFail('internal', cmd))(args);

function decode(b64: string): string {
  const bin = atob(b64);
  try {
    return decodeURIComponent(escape(bin));
  } catch {
    return bin;
  }
}

interface Loaded {
  inboxId: string | null;
  filename: string;
  text: string;
  date: string;
}

function load(a: Record<string, unknown>): Loaded {
  const id = typeof a.inbox_id === 'string' ? a.inbox_id : null;
  const given = typeof a.date === 'string' && a.date.trim() ? a.date.trim() : null;
  if (id) {
    const item = mockInboxEntry(id) ?? mockFail('not_found', `arquivo ${id} da caixa de entrada`);
    if (item.detected_kind !== 'quick_note') invalid('este arquivo não é uma anotação rápida');
    return {
      inboxId: id,
      filename: item.filename,
      text: decode(item.content_base64),
      date: given ?? item.created_at.slice(0, 10),
    };
  }
  if (typeof a.filename !== 'string' || typeof a.content_base64 !== 'string')
    invalid('informe o item da caixa de entrada ou o arquivo da anotação');
  return {
    inboxId: null,
    filename: a.filename,
    text: decode(a.content_base64),
    date: given ?? today(),
  };
}

const compact = (s: string) => fold(s).replace(/ /g, '');

async function build(l: Loaded): Promise<QuickNotePreview> {
  const parsed = parseNote(l.text, l.date);
  const accounts = rows('account').filter((a) => !a.archived);
  const done = (l.inboxId && launched.get(l.inboxId)) || new Map<number, string>();
  const drafts: QuickNoteDraft[] = [];
  for (const n of parsed.lines) {
    const kind = n.amount < 0 ? 'expense' : 'income';
    let warning: string | null = null;
    let explicit = null as (typeof accounts)[number] | null;
    if (n.account) {
      const key = compact(n.account);
      explicit =
        accounts.find((a) => compact(a.name) === key) ??
        (() => {
          const starts = accounts.filter((a) => compact(a.name).startsWith(key));
          return starts.length === 1 ? starts[0]! : null;
        })();
      if (!explicit) warning = `nenhuma conta com o nome ${n.account}; escolha a conta`;
    }
    const sug = (
      (await call('transactions.suggest', {
        text: n.description,
        kind,
        limit: 1,
        ...(explicit ? { account_id: explicit.id } : {}),
      })) as TxnSuggestion[]
    ).find((s) => s.kind === kind);
    const account = explicit ?? accounts.find((a) => a.id === sug?.account_id) ?? null;
    const txnId = done.get(n.line);
    drafts.push({
      line: n.line,
      text: n.text,
      date: n.date,
      amount: n.amount,
      description: n.description,
      tags: n.tags,
      account_hint: n.account,
      account_id: account?.id ?? null,
      account_name: account?.name ?? null,
      category_id: sug?.category_id ?? null,
      category_path: sug?.category_path ?? null,
      warning,
      launched: txnId && rows('txn').some((t) => t.id === txnId) ? txnId : null,
    });
  }
  return {
    inbox_id: l.inboxId,
    filename: l.filename,
    date: l.date,
    drafts,
    unread: parsed.unread,
  };
}

registerMockHandlers(
  guarded({
    'import.note_preview': (a) => build(load(a)),
    'import.note_commit': async (a): Promise<QuickNoteCommitResult> => {
      const l = load(a);
      const prev = await build(l);
      const picked = Array.isArray(a.lines) ? (a.lines as Record<string, unknown>[]) : [];
      const inputs: { line: number; args: Record<string, unknown> }[] = [];
      for (const c of picked) {
        const d =
          prev.drafts.find((x) => x.line === c.line) ??
          invalid(`a linha ${String(c.line)} não é um lançamento lido da anotação`);
        if (d.launched || inputs.some((i) => i.line === d.line)) continue;
        const account =
          (typeof c.account_id === 'string' && c.account_id) ||
          d.account_id ||
          invalid(`escolha a conta da linha ${d.line}`);
        const category = 'category_id' in c ? (c.category_id as string | null) : d.category_id;
        inputs.push({
          line: d.line,
          args: {
            account_id: account,
            date: d.date,
            amount: d.amount,
            description: d.description,
            ...(category ? { category_id: category } : {}),
            ...(d.tags.length ? { tags: d.tags } : {}),
          },
        });
      }
      let created: string[] = [];
      let changeSetId: string | null = null;
      if (inputs.length) {
        const n = inputs.length;
        const rec = write(
          `Anotação rápida lançada: ${n === 1 ? '1 lançamento' : `${n} lançamentos`} de ${l.filename}`,
          () => {
            const ids = inputs.map((i) => create(i.args));
            linkCategoryPayments(ids);
            return ids;
          },
        );
        created = rec.value;
        changeSetId = rec.changeSetId;
        if (l.inboxId) {
          const m = launched.get(l.inboxId) ?? new Map<number, string>();
          inputs.forEach((i, k) => m.set(i.line, created[k]!));
          launched.set(l.inboxId, m);
        }
      }
      const after = await build(l);
      const remaining = after.drafts.filter((d) => !d.launched).length;
      let item = null;
      if (l.inboxId) {
        const entry = mockInboxEntry(l.inboxId)!;
        if (
          remaining === 0 &&
          (after.unread.length === 0 || a.confirm_unread === true) &&
          entry.status === 'pending'
        )
          entry.status = 'imported';
        const { content_base64: _c, ...view } = entry;
        item = view;
      }
      return { created, change_set_id: changeSetId, remaining, item };
    },
  }),
);
