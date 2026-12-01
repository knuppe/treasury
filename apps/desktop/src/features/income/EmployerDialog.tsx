/**
 * The employer of a CLT job in three plain questions (Brazil only;
 * docs/brazil/employer-charges.md): who the employer is, the company's size and what it does,
 * each with "I don't know". The CNAE, the payroll relief and the FAP wait under "More options".
 * "Look up the company" asks OpenCNPJ (only the CNPJ goes) and suggests the answers; the person
 * confirms. Opened from the Taxes screen and from the job in Family.
 */
import { useState } from 'react';

import type { CnpjLookup } from '@/api/generated/CnpjLookup';
import type { EmployerKind } from '@/api/generated/EmployerKind';
import type { EmployerProfile } from '@/api/generated/EmployerProfile';
import type { EmployerRegime } from '@/api/generated/EmployerRegime';
import type { EmployerView } from '@/api/generated/EmployerView';
import { useCnpjLookup, useEmployer, useSetEmployer } from '@/api/hooks/income';
import { Button, Dialog, Field, Input, MoreOptions, Select, toast } from '@/design/components';
import { cx } from '@/design/cx';
import { HelpTip } from '@/design/help';
import { errorMessage } from '@/features/portfolio/components/States';
import { InlineError, QueryState } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';

const OPTANTES = 'https://consopt.www8.receita.fazenda.gov.br/consultaoptantes';
const CNPJ_CARD =
  'https://solucoes.receita.fazenda.gov.br/servicos/cnpjreva/cnpjreva_solicitacao.asp';

const KINDS: readonly EmployerKind[] = ['company', 'household', 'charity', 'public', 'rural'];
const REGIMES: readonly EmployerRegime[] = ['simples', 'mei', 'general'];
const UNKNOWN = '__nao_sei';

const kindLabel = (k: EmployerKind) => t(`impostos-empregador-q1-${k}`);
const regimeLabel = (r: EmployerRegime) => t(`impostos-empregador-q2-${r}`);
const SECTOR: Record<string, () => string> = {
  commerce: () => t('impostos-empregador-setor-commerce'),
  industry: () => t('impostos-empregador-setor-industry'),
  construction: () => t('impostos-empregador-setor-construction'),
  technology: () => t('impostos-empregador-setor-technology'),
  bank: () => t('impostos-empregador-setor-bank'),
  finance: () => t('impostos-empregador-setor-finance'),
  transport: () => t('impostos-empregador-setor-transport'),
  health: () => t('impostos-empregador-setor-health'),
  education: () => t('impostos-empregador-setor-education'),
  services: () => t('impostos-empregador-setor-services'),
  cleaning_security: () => t('impostos-empregador-setor-cleaning-security'),
  media: () => t('impostos-empregador-setor-media'),
  association: () => t('impostos-empregador-setor-association'),
  other: () => t('impostos-empregador-setor-other'),
};
export const sectorLabel = (key: string) => SECTOR[key]?.() ?? key;

/** A vertical list of radio options, with "I don't know" last. */
function RadioList<V extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: V | undefined;
  options: readonly { value: V; label: string }[];
  onChange: (v: V | undefined) => void;
}) {
  const all: { value: V | typeof UNKNOWN; label: string }[] = [
    ...options,
    { value: UNKNOWN, label: t('impostos-empregador-nao-sei') },
  ];
  const current = value ?? UNKNOWN;
  return (
    <div role="radiogroup" aria-label={label} className="flex flex-col gap-1">
      {all.map((o) => {
        const selected = o.value === current;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={selected}
            onClick={() => onChange(o.value === UNKNOWN ? undefined : o.value)}
            className={cx(
              'flex items-center gap-2 rounded-control border px-2.5 py-1.5 text-left text-[13px] transition-colors',
              selected
                ? 'border-accent bg-accent-soft text-fg'
                : 'border-line hover:border-line-strong',
            )}
          >
            <span
              aria-hidden
              className={cx(
                'size-3 shrink-0 rounded-full border',
                selected ? 'border-accent bg-accent' : 'border-line-strong',
              )}
            />
            {o.label}
          </button>
        );
      })}
    </div>
  );
}

/** Removes the empty fields: `undefined` is "I don't know". */
function tidy(p: EmployerProfile): EmployerProfile {
  const out: EmployerProfile = {};
  if (p.kind) out.kind = p.kind;
  if (p.kind === 'company') {
    if (p.regime) out.regime = p.regime;
    if (p.sector) out.sector = p.sector;
    if (p.payroll_relief != null) out.payroll_relief = p.payroll_relief;
  }
  if (p.cnae?.trim()) out.cnae = p.cnae.trim();
  if (p.fap != null && Number.isFinite(p.fap)) out.fap = p.fap;
  return out;
}

const CONFIRM: Record<string, () => string> = {
  kind_charity: () => t('impostos-empregador-confirmar-entidade'),
  kind_rural: () => t('impostos-empregador-confirmar-rural'),
  branch: () => t('impostos-empregador-confirmar-filial'),
  inactive: () => t('impostos-empregador-confirmar-inativo'),
};

/** The company's registration found by the lookup, with the suggested answers. */
export function CnpjResult({
  lookup,
  onUse,
}: {
  lookup: Pick<CnpjLookup, 'info' | 'suggestion' | 'origin'>;
  onUse?: () => void;
}) {
  const s = lookup.suggestion;
  return (
    <div className="flex flex-col gap-1.5 rounded-card border border-line/70 px-3 py-2 text-[12.5px]">
      <span className="text-fg">
        {t('impostos-empregador-cadastro', { nome: lookup.info.legal_name })}
      </span>
      <span className="text-dim">
        {[
          s.profile.kind ? kindLabel(s.profile.kind) : null,
          s.profile.regime ? regimeLabel(s.profile.regime) : null,
          s.profile.sector ? sectorLabel(s.profile.sector) : null,
          s.profile.cnae ? `CNAE ${s.profile.cnae}` : null,
        ]
          .filter(Boolean)
          .join(' · ')}
      </span>
      {s.confirm.map((c) => (
        <span key={c} className="text-warning">
          {CONFIRM[c]?.() ?? c}
        </span>
      ))}
      <span className="text-[11.5px] text-dim">{lookup.origin}</span>
      {onUse ? (
        <div>
          <Button size="sm" variant="secondary" onClick={onUse}>
            {t('impostos-empregador-sugestao-usar')}
          </Button>
        </div>
      ) : null}
    </div>
  );
}

/** "Look up the company" with the notice of what goes out. */
export function CnpjLookupButton({
  cnpj,
  onResult,
}: {
  cnpj: string;
  onResult: (r: CnpjLookup) => void;
}) {
  const lookup = useCnpjLookup();
  return (
    <div className="flex flex-col gap-1">
      <div>
        <Button
          size="sm"
          variant="secondary"
          disabled={lookup.isPending}
          onClick={() =>
            lookup.mutate(
              { cnpj },
              {
                onSuccess: onResult,
                onError: (err) =>
                  toast({
                    tone: 'error',
                    title: t('impostos-empregador-consultar-erro'),
                    description: errorMessage(err),
                  }),
              },
            )
          }
        >
          {lookup.isPending
            ? t('impostos-empregador-consultando')
            : t('impostos-empregador-consultar')}
        </Button>
      </div>
      <p className="text-[11.5px] leading-snug text-dim">
        {t('impostos-empregador-consultar-aviso')}
      </p>
    </div>
  );
}

function Form({ view, onClose }: { view: EmployerView; onClose: () => void }) {
  const save = useSetEmployer();
  const [p, setP] = useState<EmployerProfile>(view.profile);
  const [found, setFound] = useState<Pick<CnpjLookup, 'info' | 'suggestion' | 'origin'> | null>(
    view.cnpj_info && view.suggestion && view.cnpj_origin
      ? { info: view.cnpj_info, suggestion: view.suggestion, origin: view.cnpj_origin }
      : null,
  );
  const set = <K extends keyof EmployerProfile>(k: K, v: EmployerProfile[K]) =>
    setP((x) => ({ ...x, [k]: v }));
  const company = p.kind === 'company';
  const sector = view.sectors.find((s) => s.key === p.sector);
  const advanced = p.cnae != null || p.fap != null || p.payroll_relief != null;
  const [fap, setFap] = useState(p.fap != null ? String(p.fap).replace('.', ',') : '');
  const submit = () =>
    save.mutate(
      { source_id: view.source_id, ...tidy(p) },
      {
        onSuccess: () => {
          toast({ tone: 'success', title: t('impostos-empregador-salvo') });
          onClose();
        },
      },
    );
  return (
    <div className="flex flex-col gap-4">
      {view.employer_cnpj ? (
        <div className="flex flex-col gap-2">
          {found ? (
            <CnpjResult
              lookup={found}
              onUse={() => {
                setP((x) => ({ ...x, ...found.suggestion.profile }));
                toast({ tone: 'info', title: t('impostos-empregador-sugestao-aplicada') });
              }}
            />
          ) : null}
          <CnpjLookupButton cnpj={view.employer_cnpj} onResult={(r) => setFound(r)} />
        </div>
      ) : (
        <p className="text-[12px] text-dim">{t('impostos-empregador-consultar-sem-cnpj')}</p>
      )}
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-[13px] font-medium text-fg">
          {t('impostos-empregador-q1')}
        </legend>
        <RadioList
          label={t('impostos-empregador-q1')}
          value={p.kind}
          options={KINDS.map((k) => ({ value: k, label: kindLabel(k) }))}
          onChange={(v) => set('kind', v)}
        />
      </fieldset>
      {company ? (
        <fieldset className="flex flex-col gap-2">
          <legend className="mb-1 inline-flex items-center gap-1.5 text-[13px] font-medium text-fg">
            {t('impostos-empregador-q2')}
            <HelpTip term="simples_nacional" />
          </legend>
          <RadioList
            label={t('impostos-empregador-q2')}
            value={p.regime}
            options={REGIMES.map((r) => ({ value: r, label: regimeLabel(r) }))}
            onChange={(v) => set('regime', v)}
          />
          <p className="text-[12px] leading-relaxed text-dim">
            {t('impostos-empregador-q2-ajuda')}
          </p>
          <p className="text-[12px] text-dim">
            <a
              href={OPTANTES}
              target="_blank"
              rel="noreferrer"
              className="text-accent underline-offset-2 hover:underline"
            >
              {t('impostos-empregador-q2-receita')}
            </a>
            {view.employer_cnpj
              ? ` · ${t('impostos-empregador-q2-cnpj', { cnpj: view.employer_cnpj })}`
              : ''}
          </p>
        </fieldset>
      ) : null}
      {company ? (
        <Field label={t('impostos-empregador-q3')}>
          <Select
            aria-label={t('impostos-empregador-q3')}
            value={p.sector ?? ''}
            placeholder={t('impostos-empregador-setor-escolha')}
            onValueChange={(v) => set('sector', v || undefined)}
            options={view.sectors.map((s) => ({ value: s.key, label: sectorLabel(s.key) }))}
          />
        </Field>
      ) : null}
      <MoreOptions defaultOpen={advanced} resetKey={view.source_id}>
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label={t('impostos-empregador-cnae')} hint={t('impostos-empregador-cnae-dica')}>
            <Input
              className="num"
              value={p.cnae ?? ''}
              placeholder="0000-0/00"
              onChange={(e) => set('cnae', e.target.value || undefined)}
            />
          </Field>
          <Field label={t('impostos-empregador-fap')} hint={t('impostos-empregador-fap-dica')}>
            <Input
              className="num"
              inputMode="decimal"
              value={fap}
              placeholder="1,0000"
              onChange={(e) => {
                setFap(e.target.value);
                const n = Number(e.target.value.replace(',', '.'));
                set('fap', e.target.value.trim() && Number.isFinite(n) ? n : undefined);
              }}
            />
          </Field>
          {company && sector?.relief_possible ? (
            <Field label={t('impostos-empregador-desoneracao')}>
              <Select
                aria-label={t('impostos-empregador-desoneracao')}
                value={p.payroll_relief == null ? UNKNOWN : p.payroll_relief ? 'sim' : 'nao'}
                onValueChange={(v) =>
                  set('payroll_relief', v === UNKNOWN ? undefined : v === 'sim')
                }
                options={[
                  { value: 'sim', label: t('impostos-empregador-sim') },
                  { value: 'nao', label: t('impostos-empregador-nao') },
                  { value: UNKNOWN, label: t('impostos-empregador-nao-sei') },
                ]}
              />
            </Field>
          ) : null}
          <p className="text-[12px] text-dim sm:col-span-2">
            <a
              href={CNPJ_CARD}
              target="_blank"
              rel="noreferrer"
              className="text-accent underline-offset-2 hover:underline"
            >
              {t('impostos-empregador-cnae-cartao')}
            </a>
          </p>
        </div>
      </MoreOptions>
      <InlineError error={save.error} />
      <div className="flex justify-end gap-2 border-t border-line pt-3">
        <Button variant="ghost" onClick={onClose}>
          {t('impostos-empregador-cancelar')}
        </Button>
        <Button variant="primary" loading={save.isPending} onClick={submit}>
          {t('impostos-empregador-salvar')}
        </Button>
      </div>
    </div>
  );
}

export function EmployerDialog({ sourceId, onClose }: { sourceId: string; onClose: () => void }) {
  const q = useEmployer(sourceId);
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t('impostos-empregador-dialogo-titulo', { emprego: q.data?.source_name ?? '' })}
      description={t('impostos-empregador-dialogo-descricao')}
      size="lg"
    >
      <QueryState loading={q.isPending} error={q.error} onRetry={() => void q.refetch()}>
        {q.data ? <Form key={q.data.source_id} view={q.data} onClose={onClose} /> : null}
      </QueryState>
    </Dialog>
  );
}
