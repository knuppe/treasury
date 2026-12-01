/**
 * What the employer paid because of each CLT job of the family (Brazil only;
 * docs/brazil/employer-charges.md): the employer INSS, the accident insurance, the third parties
 * and the FGTS deposit. It never adds to the taxes the family paid: the card is context, like the
 * city's revenue. Closed by default: the sentence per R$ 100, the two numbers, one line of notice,
 * the sources link and, while an answer is missing, the questions; the lines per contribution
 * wait under "See details".
 */
import { useState, type ReactNode } from 'react';

import type { EmployerCharges } from '@/api/generated/EmployerCharges';
import type { EmployerJob } from '@/api/generated/EmployerJob';
import type { Scenario } from '@/api/generated/Scenario';
import type { TaxEstimate } from '@/api/generated/TaxEstimate';
import {
  Button,
  Dialog,
  DialogClose,
  Icon,
  InstrumentCard,
  Measure,
  Money,
} from '@/design/components';
import { AutoHelp } from '@/design/help';
import { EmployerDialog } from '@/features/income/EmployerDialog';
import { slot, withSlots } from '@/features/transactions/ui/slots';
import { t } from '@/i18n';

import { formatRate, pick } from './model';
import { SourceList, sourceDate } from './SourcesDialog';

/** Cents from "R$ per 100": 27.80 → 2780. */
const per100 = (v: number) => Math.round(v * 100);

const ORIGIN: Record<string, () => string> = {
  fgts_statement: () => t('impostos-empregador-origem-extrato'),
  payslips: () => t('impostos-empregador-origem-holerites'),
  registered: () => t('impostos-empregador-origem-cadastro'),
};

const UNATTRIBUTED: Record<string, () => string> = {
  simples_revenue: () => t('impostos-empregador-nao-atribuido-simples'),
  relief_revenue: () => t('impostos-empregador-nao-atribuido-desoneracao'),
  rural_production: () => t('impostos-empregador-nao-atribuido-rural'),
};

/** The sentence: for each R$ 100 of gross salary, about R$ X and R$ Y. */
function Sentence({
  e,
  scenario,
  currency,
}: {
  e: EmployerCharges;
  scenario: Scenario;
  currency: string;
}) {
  const money = (cents: number, key: string) => (
    <Money key={key} cents={cents} currency={currency} estimated />
  );
  const hundred = <Money key="cem" cents={10_000} currency={currency} />;
  if (e.public_base > 0)
    return (
      <p className="text-[13px] leading-relaxed text-fg">
        {withSlots(
          t('impostos-empregador-frase', { cem: slot(0), publico: slot(1), fgts: slot(2) }),
          [
            hundred,
            money(per100(pick(e.public_per_100, scenario)), 'p'),
            money(per100(e.worker_per_100), 'f'),
          ],
        )}
      </p>
    );
  return (
    <div className="flex flex-col gap-1.5">
      {e.base > 0 ? (
        <p className="text-[13px] leading-relaxed text-fg">
          {withSlots(t('impostos-empregador-frase-fgts', { cem: slot(0), fgts: slot(1) }), [
            hundred,
            money(per100(e.worker_per_100), 'f'),
          ])}
        </p>
      ) : null}
      {e.range && e.range[1] > 0 ? (
        <p className="text-[12.5px] leading-relaxed text-dim">
          {withSlots(t('impostos-empregador-faixa', { de: slot(0), ate: slot(1) }), [
            money(e.range[0], 'de'),
            money(e.range[1], 'ate'),
          ])}
        </p>
      ) : null}
    </div>
  );
}

/** "How we calculate and sources": each part of the rule, in one sentence, and the laws. */
function HowDialog({ e }: { e: EmployerCharges }) {
  const section = (title: string, body: ReactNode) => (
    <section aria-label={title} className="flex flex-col gap-2">
      <h3 className="label-caps text-fg">{title}</h3>
      {body}
    </section>
  );
  const p = (text: string) => <p className="text-[13px] leading-relaxed text-fg">{text}</p>;
  return (
    <Dialog
      trigger={
        <Button size="sm" variant="ghost" icon={<Icon name="info" size={13} />}>
          {t('impostos-empregador-como')}
        </Button>
      }
      title={t('impostos-empregador-como')}
      description={t('impostos-empregador-fontes-descricao')}
      size="lg"
      footer={
        <DialogClose asChild>
          <Button>{t('comum-fechar')}</Button>
        </DialogClose>
      }
    >
      {section(
        t('impostos-empregador-fontes-base-titulo'),
        p(t('impostos-empregador-fontes-base')),
      )}
      {section(
        t('impostos-empregador-fontes-regras-titulo'),
        <ul className="flex list-disc flex-col gap-1.5 pl-5 text-[13px] leading-relaxed text-fg">
          <li>{t('impostos-empregador-fontes-regra-geral')}</li>
          <li>{t('impostos-empregador-fontes-regra-simples')}</li>
          <li>{t('impostos-empregador-fontes-regra-mei')}</li>
          <li>{t('impostos-empregador-fontes-regra-desoneracao')}</li>
          <li>{t('impostos-empregador-fontes-regra-domestico')}</li>
          <li>{t('impostos-empregador-fontes-regra-outros')}</li>
        </ul>,
      )}
      {section(
        t('impostos-empregador-fontes-cenarios-titulo'),
        p(t('impostos-empregador-fontes-cenarios')),
      )}
      <p className="text-[12px] text-dim">
        {t('impostos-empregador-fontes-versao', {
          versao: e.data_version,
          data: sourceDate(e.data_updated),
        })}
      </p>
      {section(
        t('impostos-empregador-fontes-lista', { n: e.sources.length }),
        <SourceList sources={e.sources} />,
      )}
    </Dialog>
  );
}

function JobDetails({
  job: j,
  scenario,
  currency,
  onEdit,
}: {
  job: EmployerJob;
  scenario: Scenario;
  currency: string;
  onEdit: () => void;
}) {
  const title = t('impostos-empregador-emprego', { membro: j.member_name, emprego: j.name });
  return (
    <section aria-label={title} className="flex flex-col gap-2 border-t border-line/60 pt-3">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h3 className="text-[13px] font-medium text-fg">
          {title}
          {j.employer ? <span className="font-normal text-dim">{` · ${j.employer}`}</span> : null}
        </h3>
        <Button size="sm" variant="ghost" onClick={onEdit}>
          {t('impostos-empregador-editar')}
        </Button>
      </div>
      {j.base_origin === 'none' ? (
        <p className="text-[12.5px] text-dim">{t('impostos-empregador-sem-base')}</p>
      ) : (
        <p className="text-[12.5px] text-dim">
          {withSlots(
            t('impostos-empregador-base', {
              valor: slot(0),
              origem:
                (ORIGIN[j.base_origin]?.() ?? j.base_origin) +
                (j.partly_estimated ? `; ${t('impostos-empregador-parcial')}` : ''),
            }),
            [<Money key="b" cents={j.base} currency={currency} estimated />],
          )}
        </p>
      )}
      {j.profile_state === 'regime_missing' ? (
        <p className="text-[12.5px] text-dim">{t('impostos-empregador-falta-empregador')}</p>
      ) : j.profile_state === 'sector_missing' ? (
        <p className="text-[12.5px] text-dim">{t('impostos-empregador-falta-setor')}</p>
      ) : null}
      {j.lines.length > 0 && j.base > 0 ? (
        <ul
          className="flex flex-col gap-2"
          aria-label={t('impostos-empregador-linhas', { emprego: j.name })}
        >
          {j.lines.map((l) => (
            <li key={l.key} className="flex flex-col gap-0.5">
              <div className="flex items-baseline justify-between gap-3 text-[13px]">
                <span className="inline-flex items-center gap-1.5 text-fg">
                  {l.label}
                  <AutoHelp label={l.label} />
                </span>
                <span className="flex items-baseline gap-3 whitespace-nowrap">
                  <span className="num text-[12px] text-dim">
                    {t('impostos-empregador-taxa', { taxa: formatRate(pick(l.rate, scenario)) })}
                  </span>
                  <Money
                    cents={pick(l.amount, scenario)}
                    currency={currency}
                    estimated={l.estimated}
                  />
                </span>
              </div>
              <span className="text-[11.5px] leading-snug text-dim">
                {l.destination} {l.legal_basis}
              </span>
            </li>
          ))}
        </ul>
      ) : null}
      {j.unattributed.map((u) => (
        <p key={u} className="text-[12.5px] leading-relaxed text-dim">
          {UNATTRIBUTED[u]?.() ?? u}
        </p>
      ))}
    </section>
  );
}

export function EmployerCard({
  estimate: e,
  scenario,
}: {
  estimate: TaxEstimate;
  scenario: Scenario;
}) {
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const emp = e.employer;
  if (!emp) return null;
  const pending = emp.jobs.filter((j) => j.profile_state !== 'complete');
  return (
    <InstrumentCard
      index="10.13"
      title={t('impostos-empregador-titulo')}
      className="@min-[1040px]:col-span-12"
      headingLevel={2}
    >
      <div className="flex flex-col gap-3">
        <Sentence e={emp} scenario={scenario} currency={e.currency} />
        <div className="grid grid-cols-1 gap-4 @min-[560px]:grid-cols-2">
          <Measure
            size="md"
            label={t('impostos-empregador-publico')}
            value={
              emp.public_base > 0 ? (
                <Money cents={pick(emp.public_total, scenario)} currency={e.currency} estimated />
              ) : (
                '—'
              )
            }
            hint={
              emp.public_base > 0
                ? t('impostos-empregador-publico-dica')
                : t('impostos-empregador-publico-pendente')
            }
          />
          <Measure
            size="md"
            label={t('impostos-empregador-fgts')}
            value={<Money cents={emp.worker_total} currency={e.currency} estimated />}
            hint={t('impostos-empregador-fgts-dica')}
          />
        </div>
        <p className="text-[12px] leading-relaxed text-dim">{t('impostos-empregador-aviso')}</p>
        <div className="flex flex-wrap items-center gap-2">
          {pending.map((j) => (
            <Button
              key={j.source_id}
              size="sm"
              variant="secondary"
              onClick={() => setEditing(j.source_id)}
            >
              {t('impostos-empregador-perguntas', { emprego: j.name })}
            </Button>
          ))}
          <HowDialog e={emp} />
          <Button
            size="sm"
            variant="ghost"
            aria-expanded={open}
            icon={<Icon name={open ? 'chevronDown' : 'chevronRight'} size={12} />}
            onClick={() => setOpen((o) => !o)}
          >
            {open
              ? t('impostos-empregador-ocultar-detalhes')
              : t('impostos-empregador-ver-detalhes')}
          </Button>
        </div>
        {open ? (
          <div className="flex flex-col gap-3">
            {emp.jobs.map((j) => (
              <JobDetails
                key={j.source_id}
                job={j}
                scenario={scenario}
                currency={e.currency}
                onEdit={() => setEditing(j.source_id)}
              />
            ))}
            {emp.notes.length ? (
              <ul className="flex flex-col gap-1 text-[12px] leading-snug text-dim">
                {emp.notes.map((n) => (
                  <li key={n}>{n}</li>
                ))}
              </ul>
            ) : null}
          </div>
        ) : null}
      </div>
      {editing ? <EmployerDialog sourceId={editing} onClose={() => setEditing(null)} /> : null}
    </InstrumentCard>
  );
}

/** The second number of the top summary: never added to the total above it. */
export function employerSummary(e: TaxEstimate, scenario: Scenario) {
  const emp = e.employer;
  if (!emp) return null;
  return (
    <Measure
      size="lg"
      label={t('impostos-empregador-resumo')}
      value={
        emp.public_base > 0 ? (
          <Money cents={pick(emp.public_total, scenario)} currency={e.currency} estimated />
        ) : (
          '—'
        )
      }
      hint={
        emp.public_base > 0
          ? t('impostos-empregador-resumo-dica')
          : t('impostos-empregador-resumo-pendente')
      }
    />
  );
}
