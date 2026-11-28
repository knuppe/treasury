/**
 * Brazil's consumption tax reform on the Taxes screen (docs/brazil/consumption-tax-reform.md),
 * only for a family living in Brazil (`CountryFeatures.tax_reform`):
 *
 * - `ReformCard`: the calendar from 2026 to 2033, the rates in force in the year on screen,
 *   what the law still leaves open and the sources. A rate nobody fixed yet shows as "not
 *   defined yet", never as a number.
 * - `ItemizedCard`: CBS, IBS and Imposto Seletivo written on the invoices read in the period.
 *   They are part of the receipts' tax, not an addition to the estimate.
 * - `TreatmentBadge`: how the reform treats a consumption group or a receipt item.
 * - `CashbackCard`: the family's answer about the CadÚnico, the income test ("may be
 *   entitled", never "is"), what came in and what the invoices read indicate.
 */
import type { Enrollment } from '@/api/generated/Enrollment';
import type { ReformOverview } from '@/api/generated/ReformOverview';
import type { ReformPeriod } from '@/api/generated/ReformPeriod';
import type { ReformStatus } from '@/api/generated/ReformStatus';
import type { TaxEstimate } from '@/api/generated/TaxEstimate';
import type { TreatmentInfo } from '@/api/generated/TreatmentInfo';
import { useCountryFeatures } from '@/api/hooks/country';
import { useSetRefundEnrollment, useTaxRefund, useTaxReform } from '@/api/hooks/taxBurden';
import { Icon, InstrumentCard, KeyValue, Money, toast, Tooltip } from '@/design/components';
import { errorMessage } from '@/features/portfolio/components/States';
import { cx } from '@/design/cx';
import { t } from '@/i18n';
import { formatDate, formatMoney, formatMonthShort } from '@/lib/format';

import { formatRate } from './model';
import { sourceDate } from './SourcesDialog';

const STATUS_LABEL: Record<ReformStatus, () => string> = {
  law: () => t('reforma-status-law'),
  provisional: () => t('reforma-status-provisional'),
  undefined: () => t('reforma-status-undefined'),
};

function StatusTag({ status }: { status: ReformStatus }) {
  return (
    <span
      className={cx(
        'label-caps inline-flex items-center rounded-[3px] border px-1.5 py-px text-[10px] whitespace-nowrap',
        status === 'law' ? 'border-line text-dim' : 'border-warning/60 text-warning',
      )}
    >
      {STATUS_LABEL[status]()}
    </span>
  );
}

const rate = (v: number | null) => (v == null ? t('reforma-sem-aliquota') : formatRate(v));

function PeriodRates({ period: p }: { period: ReformPeriod }) {
  const ibs = p.ibs_state == null || p.ibs_city == null ? null : p.ibs_state + p.ibs_city;
  return (
    <KeyValue
      layout="stacked"
      items={[
        { label: t('reforma-cbs'), value: rate(p.cbs) },
        { label: t('reforma-ibs'), value: rate(ibs) },
        { label: t('reforma-soma'), value: rate(p.standard_total) },
        {
          label: t('reforma-icms-iss'),
          value:
            p.legacy_factor === 0
              ? t('reforma-icms-iss-extintos')
              : t('reforma-icms-iss-valor', { fator: String(p.legacy_factor) }),
        },
      ]}
    />
  );
}

function SourceLinks({ overview: o, ids }: { overview: ReformOverview; ids: readonly string[] }) {
  const sources = o.sources.filter((s) => ids.includes(s.id));
  if (sources.length === 0) return null;
  return (
    <span className="flex flex-wrap gap-x-3 gap-y-0.5">
      {sources.map((s) => (
        <a
          key={s.id}
          href={s.url}
          target="_blank"
          rel="noreferrer"
          title={s.title}
          className="text-[12px] leading-snug text-accent underline-offset-2 hover:underline"
        >
          {s.publisher}
        </a>
      ))}
    </span>
  );
}

/** The calendar, the rates of the year on screen and the open points. */
export function ReformCard({ year }: { year: number }) {
  const on = useCountryFeatures().tax_reform;
  // The year on screen decides what "in force" means: its last day, or today in the current one.
  const today = new Date().getFullYear();
  const reform = useTaxReform(on, year === today ? null : `${year}-12-31`);
  if (!on) return null;
  const o = reform.data;
  return (
    <InstrumentCard
      index="10.13"
      title={t('reforma-titulo')}
      className="@min-[1040px]:col-span-12"
      headingLevel={2}
      footer={
        o ? (
          <p className="text-[12px] leading-snug text-dim">
            {o.disclaimer} {t('reforma-dados-de', { data: sourceDate(o.updated) })}.{' '}
            {t('reforma-tabelas', {
              versao: o.upstream.release,
              data: sourceDate(o.upstream.date),
            })}
          </p>
        ) : undefined
      }
    >
      {!o ? (
        <p className="text-[13px] text-dim">{t('reforma-carregando')}</p>
      ) : (
        <div className="grid grid-cols-1 gap-6 @min-[1040px]:grid-cols-12">
          <div className="flex flex-col gap-3 @min-[1040px]:col-span-7">
            <p className="text-[12.5px] leading-relaxed text-dim">{t('reforma-texto')}</p>
            <ol className="flex flex-col" aria-label={t('reforma-calendario')}>
              {o.milestones.map((m, i) => (
                <li
                  key={`${m.date}-${m.key}`}
                  className="grid grid-cols-[14px_1fr] gap-x-3"
                  aria-current={m.reached && !o.milestones[i + 1]?.reached ? 'step' : undefined}
                >
                  <span className="flex flex-col items-center" aria-hidden>
                    <span
                      className={cx(
                        'mt-1.5 h-2 w-2 shrink-0 rounded-full border',
                        m.reached ? 'border-accent bg-accent' : 'border-line-strong',
                      )}
                    />
                    {i + 1 < o.milestones.length ? (
                      <span className="w-px flex-1 bg-line/70" />
                    ) : null}
                  </span>
                  <div className="flex flex-col gap-0.5 pb-3">
                    <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                      <span className="num text-[12px] text-dim">{formatDate(m.date)}</span>
                      <span className={cx('text-[13px]', m.reached ? 'text-fg' : 'text-dim')}>
                        {m.title}
                      </span>
                      {m.status !== 'law' ? <StatusTag status={m.status} /> : null}
                      {m.reached ? (
                        <span className="label-caps text-[10px] text-accent">
                          {t('reforma-marco-vale')}
                        </span>
                      ) : null}
                    </div>
                    <p className="text-[12.5px] leading-snug text-dim">{m.detail}</p>
                    <p className="text-[11.5px] leading-snug text-dim/80">
                      {t('reforma-base-legal', { texto: m.legal })}
                    </p>
                  </div>
                </li>
              ))}
            </ol>
          </div>
          <div className="flex flex-col gap-4 @min-[1040px]:col-span-5">
            {o.period ? (
              <section className="flex flex-col gap-2" aria-label={o.period.title}>
                <h3 className="label-caps flex flex-wrap items-center gap-2 text-fg">
                  {year === today ? t('reforma-hoje') : t('reforma-em-ano', { ano: String(year) })}
                  <StatusTag status={o.period.status} />
                </h3>
                <p className="text-[13px] text-fg">{o.period.title}</p>
                <PeriodRates period={o.period} />
                <p className="text-[11.5px] leading-snug text-dim/80">
                  {t('reforma-base-legal', { texto: o.period.legal })}
                </p>
                <SourceLinks overview={o} ids={o.period.source_ids} />
              </section>
            ) : null}
            <section className="flex flex-col gap-1.5" aria-label={t('reforma-negocio-titulo')}>
              <h3 className="label-caps text-fg">{t('reforma-negocio-titulo')}</h3>
              <ul className="flex flex-col gap-1.5 text-[12.5px] leading-snug text-dim">
                {o.business.limits.map((l) => (
                  <li key={l.year} className="flex flex-col gap-0.5">
                    <span>
                      {t('reforma-negocio-mei', {
                        valor: formatMoney(l.mei),
                        ano: String(l.year),
                      })}
                    </span>
                    <span>
                      {t('reforma-negocio-nano', {
                        valor: formatMoney(l.nano),
                        ano: String(l.year),
                        motoristas: formatMoney(l.nano_drivers),
                      })}
                    </span>
                  </li>
                ))}
                <li>
                  {t('reforma-negocio-aluguel', {
                    valor: formatMoney(o.business.rent_income),
                    imoveis: String(o.business.rent_properties),
                  })}
                </li>
              </ul>
              <p className="text-[11.5px] leading-snug text-dim/80">
                {t('reforma-base-legal', { texto: o.business.legal })}
              </p>
            </section>
            <section className="flex flex-col gap-2" aria-label={t('reforma-aberto-titulo')}>
              <h3 className="label-caps text-fg">{t('reforma-aberto-titulo')}</h3>
              <ul className="flex flex-col gap-2 text-[12.5px] leading-snug text-dim">
                {o.open_points.map((p) => (
                  <li key={p.key} className="flex gap-2">
                    <Icon name="info" size={12} className="mt-0.5 shrink-0" />
                    <span className="flex flex-col gap-0.5">
                      <span>{p.text}</span>
                      <SourceLinks overview={o} ids={p.source_ids} />
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          </div>
        </div>
      )}
    </InstrumentCard>
  );
}

/** CBS, IBS and Imposto Seletivo written on the invoices read in the period. */
export function ItemizedCard({ estimate: e }: { estimate: TaxEstimate }) {
  const on = useCountryFeatures().tax_reform;
  // Before the 2026 test year no invoice itemizes anything: the card would only be noise.
  if (!on || e.dataset.country !== 'BR' || e.year < 2026) return null;
  const it = e.itemized;
  const total = it ? it.cbs + it.ibs + it.selective : 0;
  return (
    <InstrumentCard
      index="10.14"
      title={t('reforma-destacado-titulo')}
      className="@min-[1040px]:col-span-6"
      headingLevel={2}
    >
      {!it ? (
        <p className="text-[13px] leading-relaxed text-dim">{t('reforma-destacado-vazio')}</p>
      ) : (
        <div className="flex flex-col gap-3">
          <p className="text-[12.5px] leading-relaxed text-dim">{t('reforma-destacado-texto')}</p>
          <KeyValue
            layout="stacked"
            items={[
              { label: t('reforma-cbs'), value: <Money cents={it.cbs} currency={e.currency} /> },
              { label: t('reforma-ibs'), value: <Money cents={it.ibs} currency={e.currency} /> },
              {
                label: t('reforma-seletivo'),
                value: <Money cents={it.selective} currency={e.currency} />,
              },
              {
                label: t('reforma-destacado-total'),
                value: (
                  <span className="inline-flex flex-wrap items-baseline gap-x-2">
                    <Money cents={total} currency={e.currency} />
                    {it.paid > 0 ? (
                      <span className="text-dim">
                        {t('reforma-destacado-do-pago', {
                          pct: formatRate((total / it.paid) * 100, 1),
                        })}
                      </span>
                    ) : null}
                  </span>
                ),
              },
              ...(it.refund > 0
                ? [
                    {
                      label: t('reforma-devolvido'),
                      value: <Money cents={it.refund} currency={e.currency} />,
                    },
                  ]
                : []),
              { label: t('reforma-destacado-notas'), value: String(it.receipts) },
            ]}
          />
        </div>
      )}
    </InstrumentCard>
  );
}

/** What the tooltip of a treatment says: Imposto Seletivo, cashback, where it came from. */
export function treatmentNotes(x: TreatmentInfo): string[] {
  const out: string[] = [];
  if (x.selective === 'all') out.push(t('reforma-seletivo-all'));
  if (x.selective === 'some') out.push(t('reforma-seletivo-some'));
  out.push(
    x.cashback === 'utilities'
      ? t('reforma-cashback-utilities')
      : x.cashback === 'other'
        ? t('reforma-cashback-other')
        : t('reforma-cashback-none'),
  );
  out.push(
    x.origin === 'document'
      ? t('reforma-origem-document')
      : x.origin === 'ncm'
        ? t('reforma-origem-ncm')
        : x.origin === 'category'
          ? t('reforma-origem-category')
          : t('reforma-origem-group'),
  );
  if (x.annex) out.push(t('reforma-anexo', { anexo: x.annex }));
  if (x.legal) out.push(t('reforma-base-legal', { texto: x.legal }));
  return out;
}

/** How the reform treats a group or an item: the label, with the details on hover. */
export function TreatmentBadge({
  treatment: x,
  className,
}: {
  treatment: TreatmentInfo | null | undefined;
  className?: string;
}) {
  if (!x) return null;
  const certain = x.origin === 'document' || x.origin === 'ncm';
  return (
    <Tooltip
      side="left"
      content={
        <div className="flex max-w-72 flex-col gap-1 py-0.5 text-[12px]">
          <span className="text-fg">{x.label}</span>
          {x.class ? <span className="text-dim">{x.class.description}</span> : null}
          {treatmentNotes(x).map((n) => (
            <span key={n} className="text-dim">
              {n}
            </span>
          ))}
        </div>
      }
    >
      <span
        tabIndex={0}
        className={cx(
          'inline-flex items-center gap-1 rounded-sm text-[12px] underline decoration-dotted underline-offset-4 focus-visible:outline focus-visible:outline-accent',
          certain ? 'text-fg decoration-line-strong' : 'text-dim decoration-line',
          className,
        )}
      >
        {x.label}
        {x.selective === 'all' ? (
          <span className="label-caps text-[10px] text-warning">{t('reforma-seletivo')}</span>
        ) : null}
      </span>
    </Tooltip>
  );
}

const ANSWERS: readonly { value: Enrollment; label: () => string }[] = [
  { value: 'yes', label: () => t('reforma-cashback-sim') },
  { value: 'no', label: () => t('reforma-cashback-nao') },
  { value: 'unknown', label: () => t('reforma-cashback-nao-sei') },
];

/** The cashback: the question about the CadÚnico, the income test and the amounts. */
export function CashbackCard({ estimate: e }: { estimate: TaxEstimate }) {
  const on = useCountryFeatures().tax_reform && e.dataset.country === 'BR' && e.year >= 2026;
  const today = new Date().getFullYear();
  const refund = useTaxRefund(on, e.year === today ? null : e.year);
  const save = useSetRefundEnrollment();
  if (!on) return null;
  const r = refund.data;
  const answer = (value: Enrollment) =>
    save.mutate(
      // Choosing the current answer again clears it.
      { enrollment: r?.enrollment === value ? null : value },
      {
        onError: (err) =>
          toast({
            tone: 'error',
            title: t('reforma-cashback-erro'),
            description: errorMessage(err),
          }),
      },
    );
  return (
    <InstrumentCard
      index="10.15"
      title={t('reforma-cashback-titulo')}
      className="@min-[1040px]:col-span-6"
      headingLevel={2}
    >
      {!r ? (
        <p className="text-[13px] text-dim">{t('reforma-carregando')}</p>
      ) : (
        <div className="flex flex-col gap-3">
          <p className="text-[12.5px] leading-relaxed text-dim">{t('reforma-cashback-texto')}</p>
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
            <span id="cashback-pergunta" className="text-[13px] text-fg">
              {t('reforma-cashback-pergunta')}
            </span>
            <div role="radiogroup" aria-labelledby="cashback-pergunta" className="flex gap-1.5">
              {ANSWERS.map((a) => (
                <button
                  key={a.value}
                  type="button"
                  role="radio"
                  aria-checked={r.enrollment === a.value}
                  disabled={save.isPending}
                  onClick={() => answer(a.value)}
                  className="chip"
                >
                  {a.label()}
                </button>
              ))}
            </div>
          </div>
          {r.enrollment === 'no' ? (
            <p className="text-[12.5px] leading-relaxed text-dim">
              {t('reforma-cashback-de-lado')}
            </p>
          ) : (
            <>
              {r.income.no_income ? (
                <p className="text-[12.5px] leading-relaxed text-dim">
                  {t('reforma-cashback-sem-renda')}
                </p>
              ) : (
                <KeyValue
                  layout="stacked"
                  items={[
                    {
                      label: t('reforma-cashback-renda'),
                      value: (
                        <span className="inline-flex flex-wrap items-baseline gap-x-2">
                          <Money cents={r.income.per_person} currency={r.currency} />
                          <span className={r.income.within ? 'text-accent' : 'text-dim'}>
                            {r.income.within
                              ? t('reforma-cashback-dentro')
                              : t('reforma-cashback-acima')}
                          </span>
                          <span className="text-dim">
                            {t('reforma-cashback-renda-dica', {
                              de: formatMonthShort(r.income.from_month),
                              ate: formatMonthShort(r.income.to_month),
                              pessoas: String(r.income.members),
                            })}
                          </span>
                        </span>
                      ),
                    },
                    {
                      label: t('reforma-cashback-limite', { ano: String(r.income.min_wage_year) }),
                      value: <Money cents={r.income.limit} currency={r.currency} />,
                    },
                  ]}
                />
              )}
              {r.may_qualify && r.enrollment !== 'yes' ? (
                <p className="text-[12.5px] leading-relaxed text-fg">
                  {t('reforma-cashback-pode')}
                </p>
              ) : null}
              {!r.relevant && !r.income.no_income ? (
                <p className="text-[12.5px] leading-relaxed text-dim">
                  {t('reforma-cashback-acima-texto')}
                </p>
              ) : null}
              {r.relevant ? (
                <>
                  <KeyValue
                    layout="stacked"
                    items={[
                      {
                        label: t('reforma-cashback-recebido', { ano: String(r.year) }),
                        value: <Money cents={r.received.total} currency={r.currency} />,
                      },
                      {
                        label: t('reforma-cashback-indicado'),
                        value: (
                          <Money
                            cents={r.indicated.cbs + r.indicated.ibs}
                            currency={r.currency}
                            estimated
                          />
                        ),
                      },
                      {
                        label: t('reforma-cashback-notas-cpf'),
                        value: String(r.indicated.receipts),
                      },
                      ...(r.indicated.on_invoices > 0
                        ? [
                            {
                              label: t('reforma-cashback-na-nota'),
                              value: (
                                <Money cents={r.indicated.on_invoices} currency={r.currency} />
                              ),
                            },
                          ]
                        : []),
                      ...(r.indicated.unidentified > 0
                        ? [
                            {
                              label: t('reforma-cashback-sem-cpf'),
                              value: t('reforma-cashback-sem-cpf-valor', {
                                notas: String(r.indicated.unidentified),
                                valor: formatMoney(r.indicated.unidentified_amount, r.currency),
                              }),
                            },
                          ]
                        : []),
                    ]}
                  />
                  {!r.received.has_category ? (
                    <p className="text-[12.5px] leading-relaxed text-dim">
                      {t('reforma-cashback-sem-categoria')}
                    </p>
                  ) : null}
                  <ul className="flex flex-col gap-1.5 text-[12px] leading-snug text-dim">
                    {r.notes.map((n) => (
                      <li key={n} className="flex gap-2">
                        <Icon name="info" size={12} className="mt-0.5 shrink-0" />
                        <span>{n}</span>
                      </li>
                    ))}
                  </ul>
                </>
              ) : null}
            </>
          )}
          <p className="text-[11.5px] leading-snug text-dim/80">
            {t('reforma-base-legal', { texto: r.rules.legal })}
          </p>
        </div>
      )}
    </InstrumentCard>
  );
}
