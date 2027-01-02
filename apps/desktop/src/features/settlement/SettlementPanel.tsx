/**
 * 02 · Família › Acerto (docs/household-settlement.md): the month's house expenses, how much
 * each one paid and how much was each one's share, in one sentence; what entered, with the
 * split of each expense (the month's, or chosen by hand); the transfers between participants; the balance accumulated since the start month and
 * "Registrar acerto", which opens the transfer dialog filled in.
 */
import { useState } from 'react';

import type { Member } from '@/api/generated/Member';
import type { Settlement } from '@/api/generated/Settlement';
import type { SettlementDebt } from '@/api/generated/SettlementDebt';
import type { SettlementEntry } from '@/api/generated/SettlementEntry';
import type { SettlementSetup } from '@/api/generated/SettlementSetup';
import {
  useMembers,
  useSettlement,
  useSettlementOff,
  useSettlementTransfer,
} from '@/api/hooks/household';
import {
  Button,
  Icon,
  IconButton,
  InstrumentCard,
  Money,
  PRIVACY_MASK,
  TechTable,
} from '@/design/components';
import { TxnDialog } from '@/features/transactions/TxnDialog';
import { t } from '@/i18n';
import { formatDate, formatMoney, formatMonthLong, formatMonthShort, todayIso } from '@/lib/format';
import { monthOf, shiftMonth } from '@/lib/months';
import { usePrivacy } from '@/state/ui';

import { EntrySplitDialog, soleOwner } from './EntrySplitDialog';
import { SettlementSetupDialog } from './SettlementSetupDialog';

/** What the expenses split by hand put on one member's share. */
function byHand(s: Settlement, memberId: string): number {
  return s.entries.reduce((sum, e) => sum + (e.shares?.[memberId] ?? 0), 0);
}

type Gender = 'female' | 'male' | 'other';

function gender(m: Member | undefined): Gender {
  const sex = m?.profile.sex;
  return sex === 'female' ? 'female' : sex === 'male' ? 'male' : 'other';
}

/** The sentence of the month: who paid more, their share, and who owes whom. */
export function settlementSentence(
  s: Settlement,
  members: readonly Member[],
  money: (cents: number) => string,
): string[] {
  if (s.total === 0 && s.entries.every((e) => e.paid_by === null)) {
    return [t('familia-acerto-frase-vazio')];
  }
  const name = (id: string) => s.members.find((m) => m.member_id === id)?.name ?? '';
  const lead =
    [...s.members].sort((a, b) => b.balance - a.balance || b.paid - a.paid)[0] ?? s.members[0]!;
  const out = [
    t('familia-acerto-frase-pagou', {
      nome: lead.name,
      pago: money(lead.paid),
      parte: money(lead.share),
      genero: gender(members.find((m) => m.id === lead.member_id)),
    }),
  ];
  if (s.debts.length === 0) out.push(t('familia-acerto-frase-quite'));
  for (const d of s.debts) {
    out.push(
      t('familia-acerto-frase-deve', {
        devedor: name(d.from_member_id),
        credor: name(d.to_member_id),
        valor: money(d.amount),
      }),
    );
  }
  return out;
}

export function SettlementPanel({ setup }: { setup: SettlementSetup }) {
  const [month, setMonth] = useState(() => monthOf(todayIso()));
  const q = useSettlement(month);
  const members = useMembers(true).data ?? [];
  const privacy = usePrivacy();
  const exclude = useSettlementTransfer();
  const off = useSettlementOff();
  const [adjusting, setAdjusting] = useState(false);
  const [paying, setPaying] = useState<SettlementDebt | null>(null);
  const [splitting, setSplitting] = useState<SettlementEntry | null>(null);
  const s = q.data;
  const currency = s?.currency;
  const money = (cents: number) => (privacy ? PRIVACY_MASK : formatMoney(cents, currency));
  const name = (id: string | null) =>
    id
      ? (s?.members.find((m) => m.member_id === id)?.name ?? '')
      : t('familia-acerto-pago-pela-casa');
  const open = s?.accumulated_debts[0] ?? null;
  const ratio = s?.members.map((m) => Math.round(m.weight * 100)).join('/') ?? '';
  const categoryOf = (e: SettlementEntry) =>
    e.reason === 'family' ? t('familia-acerto-motivo-familia') : e.category;
  const splitOf = (e: SettlementEntry) => {
    if (!e.shares) return ratio;
    const owner = soleOwner(e);
    if (owner) return t('familia-acerto-divisao-toda', { nome: name(owner) });
    return Object.entries(e.shares)
      .filter(([, v]) => v !== 0)
      .map(([id, v]) => t('familia-acerto-divisao-parte', { nome: name(id), valor: money(v) }))
      .join(' · ');
  };

  return (
    <div className="flex flex-col gap-4">
      <InstrumentCard
        title={t('familia-aba-acerto')}
        actions={
          <span className="flex items-center gap-1">
            <IconButton
              size="sm"
              label={t('familia-acerto-mes-anterior')}
              icon={<Icon name="chevronLeft" size={12} />}
              onClick={() => setMonth(shiftMonth(month, -1))}
            />
            <span aria-label={t('familia-acerto-mes')} className="num text-[13px] text-fg">
              {formatMonthLong(month)}
            </span>
            <IconButton
              size="sm"
              label={t('familia-acerto-mes-seguinte')}
              icon={<Icon name="chevronRight" size={12} />}
              onClick={() => setMonth(shiftMonth(month, 1))}
            />
          </span>
        }
      >
        {s ? (
          <div className="flex flex-col gap-3">
            <p className="text-[15px] leading-relaxed text-fg">
              {settlementSentence(s, members, money).join(' ')}
            </p>
            <ul className="flex flex-col gap-0.5 text-[12.5px] text-dim">
              {s.members.map((m) => {
                const args = {
                  nome: m.name,
                  pago: money(m.paid),
                  parte: money(m.share),
                  pct: String(Math.round(m.weight * 100)),
                };
                if (s.custom_total === 0)
                  return <li key={m.member_id}>{t('familia-acerto-membro', args)}</li>;
                const mao = byHand(s, m.member_id);
                const rest = { ...args, resto: money(s.total - s.custom_total) };
                return (
                  <li key={m.member_id}>
                    {mao === 0
                      ? t('familia-acerto-membro-resto', rest)
                      : t('familia-acerto-membro-mao', { ...rest, mao: money(mao) })}
                  </li>
                );
              })}
            </ul>
            {s.income_fallback ? (
              <p className="text-[12.5px] text-dim">{t('familia-acerto-renda-sem-dados')}</p>
            ) : null}
            {s.custom_total !== 0 ? (
              <p className="text-[12.5px] text-dim">
                {t('familia-acerto-custom-nota', {
                  valor: money(s.custom_total),
                  resto: money(s.total - s.custom_total),
                  proporcao: ratio,
                })}
              </p>
            ) : null}
            {s.outside_total !== 0 ? (
              <p className="text-[12.5px] text-dim">
                {t('familia-acerto-fora', { valor: money(s.outside_total) })}
              </p>
            ) : null}
          </div>
        ) : null}
      </InstrumentCard>

      {s ? (
        <InstrumentCard
          title={t('familia-acerto-acumulado', { mes: formatMonthShort(s.start_month) })}
          actions={
            open && open.from_account_id && open.to_account_id ? (
              <Button size="sm" variant="primary" onClick={() => setPaying(open)}>
                {t('familia-acerto-registrar')}
              </Button>
            ) : null
          }
        >
          <p className="text-[14px] text-fg">
            {s.accumulated_debts.length === 0
              ? t('familia-acerto-acumulado-quite')
              : s.accumulated_debts
                  .map((d) =>
                    t('familia-acerto-acumulado-deve', {
                      devedor: name(d.from_member_id),
                      credor: name(d.to_member_id),
                      valor: money(d.amount),
                    }),
                  )
                  .join(' ')}
          </p>
        </InstrumentCard>
      ) : null}

      {s && s.entries.length ? (
        <InstrumentCard title={t('familia-acerto-o-que-entrou')} padded={false}>
          <TechTable
            label={t('familia-acerto-o-que-entrou')}
            prefsId="Acerto: o que entrou"
            dense
            rows={s.entries}
            getRowId={(e) => `${e.txn_id}:${e.split_id ?? ''}`}
            onActivate={(e) => (e.paid_by ? setSplitting(e) : undefined)}
            columns={[
              {
                key: 'date',
                header: t('familia-acerto-col-data'),
                sortValue: (e) => e.date,
                cell: (e) => <span className="num">{formatDate(e.date)}</span>,
              },
              {
                key: 'description',
                header: t('familia-acerto-col-descricao'),
                hideable: false,
                cell: (e) => <span className="text-fg">{e.description}</span>,
              },
              {
                key: 'category',
                header: t('familia-acerto-col-categoria'),
                sortValue: categoryOf,
                cell: categoryOf,
              },
              {
                key: 'paid_by',
                header: t('familia-acerto-col-quem-pagou'),
                sortValue: (e) => name(e.paid_by),
                cell: (e) => name(e.paid_by),
              },
              {
                key: 'amount',
                header: t('familia-acerto-col-valor'),
                numeric: true,
                sortValue: (e) => e.amount,
                cell: (e) => <Money cents={e.amount} currency={s.currency} />,
              },
              {
                key: 'split',
                header: t('familia-acerto-col-divisao'),
                sortValue: (e) => (e.paid_by ? splitOf(e) : null),
                cell: (e) =>
                  e.paid_by ? (
                    <span className="flex items-center gap-1">
                      <span className={e.shares ? 'text-fg' : undefined}>{splitOf(e)}</span>
                      <IconButton
                        size="sm"
                        label={t('familia-acerto-mudar-divisao', { descricao: e.description })}
                        icon={<Icon name="sliders" size={12} />}
                        onClick={() => setSplitting(e)}
                      />
                    </span>
                  ) : null,
              },
            ]}
          />
        </InstrumentCard>
      ) : null}

      {s && s.transfers.length ? (
        <InstrumentCard title={t('familia-acerto-transferencias')}>
          <ul className="flex flex-col gap-1.5 text-[12.5px]">
            {s.transfers.map((x) => (
              <li key={x.transfer_id} className="flex flex-wrap items-center gap-2">
                <span className="num text-dim">{formatDate(x.date)}</span>
                <span className="text-fg">
                  {name(x.from_member_id)} → {name(x.to_member_id)}
                </span>
                <Money cents={x.amount} currency={s.currency} />
                {x.counted ? null : (
                  <span className="label-caps">{t('familia-acerto-nao-contada')}</span>
                )}
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={exclude.isPending}
                  onClick={() =>
                    exclude.mutate({ transfer_id: x.transfer_id, excluded: x.counted })
                  }
                >
                  {x.counted ? t('familia-acerto-nao-e-acerto') : t('familia-acerto-contar')}
                </Button>
              </li>
            ))}
          </ul>
        </InstrumentCard>
      ) : null}

      <div className="flex flex-wrap gap-2">
        <Button size="sm" variant="ghost" onClick={() => setAdjusting(true)}>
          {t('familia-acerto-ajustar')}
        </Button>
        <Button size="sm" variant="ghost" disabled={off.isPending} onClick={() => off.mutate({})}>
          {t('familia-acerto-desligar')}
        </Button>
      </div>

      {splitting && s ? (
        <EntrySplitDialog
          entry={splitting}
          members={s.members}
          currency={s.currency}
          onOpenChange={(o) => (o ? null : setSplitting(null))}
        />
      ) : null}
      {adjusting ? <SettlementSetupDialog open onOpenChange={setAdjusting} setup={setup} /> : null}
      {paying ? (
        <TxnDialog
          open
          onOpenChange={(o) => (o ? null : setPaying(null))}
          initialMode="transfer"
          initialAccountId={paying.from_account_id ?? undefined}
          initialTransfer={{
            toAccountId: paying.to_account_id ?? '',
            amount: paying.amount,
            description: t('familia-acerto-descricao-transferencia'),
          }}
          onSaved={() => setPaying(null)}
        />
      ) : null}
    </div>
  );
}
