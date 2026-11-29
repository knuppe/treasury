/**
 * Crypto operations that are not a plain purchase or sale (docs/brazil/crypto.md): a swap of
 * one crypto for another, a transfer between two accounts and a quantity received (staking,
 * airdrop, mining). One dialog with the three, picked at the top.
 *
 * - **Swap**: the crypto given and the one received, with the market value of the day in the
 *   family's currency. Left blank, the value comes from the app's quote of the crypto given.
 * - **Transfer**: the account it leaves and the account it enters. The cost goes along; when
 *   the network fee came out of the crypto, the quantity that arrived is smaller.
 * - **Received**: the quantity enters at the market value of the day, which becomes its cost.
 *
 * Editing one of the rows records the whole operation again in place of the old one
 * (`replace_id`).
 */
import { useState, type FormEvent } from 'react';

import { useAssets } from '@/api/hooks/assets';
import { useCountryInfo } from '@/api/hooks/country';
import {
  useCryptoReward,
  useCryptoSwap,
  useCryptoTransfer,
  useCryptoValue,
  useCustodyAccounts,
  useLinkedTrades,
  useTrades,
} from '@/api/hooks/portfolio';
import type { Trade } from '@/api/generated/Trade';
import type { TradeKind } from '@/api/generated/TradeKind';
import {
  Button,
  DateInput,
  Dialog,
  DialogClose,
  Field,
  Input,
  MoneyInput,
  MoreOptions,
  Select,
  toast,
} from '@/design/components';
import { t } from '@/i18n';
import { formatDate, formatMoney, todayIso } from '@/lib/format';
import { useBaseCurrency } from '@/state/currency';
import { FormError } from '@/vault/FormError';

import { AccountSelect, AssetSelect } from './components/Fields';
import { DecimalInput } from './components/DecimalInput';
import { Segmented } from './components/Segmented';
import { compareDecimal, isPositiveDecimal, minorToDecimal, productToMinor } from './decimal';

export type CryptoOpMode = 'swap' | 'transfer' | 'reward';

type RewardKind = Extract<TradeKind, 'staking' | 'airdrop' | 'mining' | 'reward'>;

const REWARD_KINDS: readonly RewardKind[] = ['staking', 'airdrop', 'mining', 'reward'];

export interface CryptoOpDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** The crypto the dialog starts with (asset page). */
  assetId?: string;
  mode?: CryptoOpMode;
  /** A row of the operation to edit (any of its legs). */
  editing?: Trade | null;
}

const MODE_LABEL: Record<CryptoOpMode, () => string> = {
  swap: () => t('carteira-cripto-troca'),
  transfer: () => t('carteira-cripto-transferencia'),
  reward: () => t('carteira-cripto-recebimento'),
};

/** The operation a trade row belongs to, or `null` for a plain trade. */
export function cryptoOpMode(kind: TradeKind | undefined): CryptoOpMode | null {
  if (kind === 'swap') return 'swap';
  if (kind === 'transfer') return 'transfer';
  if (kind === 'staking' || kind === 'airdrop' || kind === 'mining' || kind === 'reward')
    return 'reward';
  return null;
}

interface FormState {
  mode: CryptoOpMode;
  date: string | null;
  accountId: string | undefined;
  toAccountId: string | undefined;
  assetId: string | undefined;
  toAssetId: string | undefined;
  quantity: string | null;
  /** Swap: quantity received. Transfer: quantity that arrived. */
  toQuantity: string | null;
  value: number | null;
  fees: number | null;
  kind: RewardKind;
  notes: string;
}

/** An amount of a recorded leg (in the asset's currency) in the family's currency, at the leg's exchange rate. */
function legToBase(amount: number, leg: Trade, base: string): number {
  return leg.fx_rate
    ? productToMinor([minorToDecimal(amount, leg.currency), leg.fx_rate], base)
    : amount;
}

/** Value of a recorded leg in the family's currency (its gross at its exchange rate). */
function legValue(leg: Trade, base: string): number {
  return legToBase(leg.gross, leg, base);
}

function initialState(
  props: CryptoOpDialogProps,
  other: Trade | undefined,
  base: string,
): FormState {
  const e = props.editing;
  const mode = cryptoOpMode(e?.kind) ?? props.mode ?? 'swap';
  const empty: FormState = {
    mode,
    date: todayIso(),
    accountId: undefined,
    toAccountId: undefined,
    assetId: props.assetId,
    toAssetId: undefined,
    quantity: null,
    toQuantity: null,
    value: null,
    fees: 0,
    kind: 'staking',
    notes: '',
  };
  if (!e) return empty;
  // The leg that leaves (the sale side) and the leg that enters.
  const out = e.side === 'sell' ? e : other;
  const into = e.side === 'buy' ? e : other;
  const common = { ...empty, date: e.date, notes: e.notes ?? '' };
  if (mode === 'reward') {
    return {
      ...common,
      accountId: e.account_id,
      assetId: e.asset_id,
      quantity: e.quantity,
      value: legValue(e, base),
      kind: REWARD_KINDS.find((k) => k === e.kind) ?? 'reward',
    };
  }
  if (mode === 'transfer') {
    return {
      ...common,
      assetId: e.asset_id,
      accountId: out?.account_id,
      toAccountId: into?.account_id,
      quantity: out?.quantity ?? null,
      toQuantity: into && out && into.quantity !== out.quantity ? into.quantity : null,
    };
  }
  return {
    ...common,
    accountId: e.account_id,
    assetId: out?.asset_id,
    toAssetId: into?.asset_id,
    quantity: out?.quantity ?? null,
    toQuantity: into?.quantity ?? null,
    value: out ? legValue(out, base) : null,
    // The row keeps the fee in the asset's currency; the field and the command take it in the
    // family's currency.
    fees: out ? legToBase(out.fees, out, base) : 0,
  };
}

function CryptoOpForm(props: CryptoOpDialogProps & { other: Trade | undefined }) {
  const base = useBaseCurrency();
  const editing = props.editing ?? null;
  const [f, setF] = useState<FormState>(() => initialState(props, props.other, base));
  const [submitted, setSubmitted] = useState(false);
  const set = <K extends keyof FormState>(k: K, v: FormState[K]) => setF((s) => ({ ...s, [k]: v }));

  const assetsQ = useAssets({ include_archived: Boolean(editing) });
  const cryptos = (assetsQ.data ?? []).filter((a) => a.class === 'crypto');
  const accountsQ = useCustodyAccounts();
  const accounts = accountsQ.data ?? [];
  const brazil = (useCountryInfo()?.code ?? 'BR') === 'BR';

  const swap = useCryptoSwap();
  const transfer = useCryptoTransfer();
  const reward = useCryptoReward();
  const mutation = f.mode === 'swap' ? swap : f.mode === 'transfer' ? transfer : reward;

  const asset = cryptos.find((a) => a.id === f.assetId);
  // The account starts as the one where this crypto was last traded (or where it is held).
  const lastTrade = useTrades({ ...(f.assetId ? { asset_id: f.assetId } : {}), limit: 1 })
    .data?.[0];
  const accountId =
    f.accountId ??
    (lastTrade && lastTrade.asset_id === f.assetId ? lastTrade.account_id : undefined) ??
    asset?.account_id ??
    accounts[0]?.id;
  const quantityOk = f.quantity != null && isPositiveDecimal(f.quantity);
  const toQuantityOk = f.toQuantity != null && isPositiveDecimal(f.toQuantity);

  // The quote the core falls back on when the value is left blank (swap and received).
  const quote = useCryptoValue(
    f.mode !== 'transfer' && f.assetId && quantityOk && f.date
      ? { asset_id: f.assetId, quantity: f.quantity!, date: f.date }
      : null,
  );
  const quoted = quote.data?.value ?? null;
  const needsValue = f.mode !== 'transfer';

  const errors = {
    date: !f.date ? t('carteira-erro-data') : null,
    asset: !f.assetId ? t('carteira-erro-escolha-ativo') : null,
    toAsset:
      f.mode === 'swap' && (!f.toAssetId || f.toAssetId === f.assetId)
        ? t('carteira-cripto-erro-ativos')
        : null,
    account: !accountId ? t('carteira-erro-escolha-conta-corretora') : null,
    toAccount:
      f.mode === 'transfer' && (!f.toAccountId || f.toAccountId === accountId)
        ? t('carteira-cripto-erro-contas')
        : null,
    quantity: !quantityOk ? t('carteira-erro-quantidade') : null,
    toQuantity:
      f.mode === 'swap' && !toQuantityOk
        ? t('carteira-erro-quantidade')
        : f.mode === 'transfer' &&
            f.toQuantity != null &&
            (!toQuantityOk || (quantityOk && compareDecimal(f.toQuantity, f.quantity!) > 0))
          ? t('carteira-cripto-erro-recebida')
          : null,
    value:
      needsValue && f.value == null && quoted == null && !quote.isPending
        ? t('carteira-cripto-erro-valor')
        : needsValue && f.value != null && f.value <= 0
          ? t('carteira-cripto-erro-valor')
          : null,
  };
  const invalid = Object.values(errors).some(Boolean);
  const show = (e: string | null) => (submitted ? e : null) ?? undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    setSubmitted(true);
    if (invalid || !f.date || !f.assetId || !accountId || !f.quantity) return;
    const done = {
      onSuccess: () => {
        toast({ tone: 'success', title: t('carteira-cripto-registrada') });
        props.onOpenChange(false);
      },
    };
    const shared = {
      date: f.date,
      ...(f.notes.trim() ? { notes: f.notes.trim() } : {}),
      ...(editing ? { replace_id: editing.id } : {}),
    };
    if (f.mode === 'swap' && f.toAssetId && f.toQuantity) {
      swap.mutate(
        {
          ...shared,
          account_id: accountId,
          from_asset_id: f.assetId,
          from_quantity: f.quantity,
          to_asset_id: f.toAssetId,
          to_quantity: f.toQuantity,
          ...(f.value != null ? { value: f.value } : {}),
          ...(f.fees ? { fees: f.fees } : {}),
        },
        done,
      );
    } else if (f.mode === 'transfer' && f.toAccountId) {
      transfer.mutate(
        {
          ...shared,
          asset_id: f.assetId,
          from_account_id: accountId,
          to_account_id: f.toAccountId,
          quantity: f.quantity,
          ...(f.toQuantity ? { received_quantity: f.toQuantity } : {}),
        },
        done,
      );
    } else if (f.mode === 'reward') {
      reward.mutate(
        {
          ...shared,
          asset_id: f.assetId,
          account_id: accountId,
          quantity: f.quantity,
          kind: f.kind,
          ...(f.value != null ? { value: f.value } : {}),
        },
        done,
      );
    }
  };

  const valueHint = quote.data
    ? quoted != null && quote.data.price_date
      ? t('carteira-cripto-valor-cotacao', {
          data: formatDate(quote.data.price_date),
          valor: formatMoney(quoted, base),
        })
      : t('carteira-cripto-valor-sem-cotacao')
    : undefined;

  const assetField = (label: string, value: string | undefined, key: 'assetId' | 'toAssetId') => (
    <Field
      label={label}
      error={show(key === 'assetId' ? errors.asset : errors.toAsset)}
      hint={
        cryptos.length === 0 && !assetsQ.isPending ? t('carteira-cripto-sem-ativos') : undefined
      }
    >
      <AssetSelect assets={cryptos} value={value} onChange={(v) => set(key, v)} />
    </Field>
  );
  const valueField = (
    <Field label={t('carteira-cripto-valor')} error={show(errors.value)} hint={valueHint}>
      <MoneyInput value={f.value} onValueChange={(v) => set('value', v)} currency={base} />
    </Field>
  );

  return (
    <form
      onSubmit={submit}
      noValidate
      className="flex flex-col gap-4"
      aria-label={t('carteira-cripto-titulo')}
    >
      {editing ? (
        // The kind of a recorded operation does not change in an edit.
        <span className="label-caps">{MODE_LABEL[f.mode]()}</span>
      ) : (
        <Segmented<CryptoOpMode>
          label={t('carteira-cripto-modo')}
          value={f.mode}
          onChange={(v) => set('mode', v)}
          options={[
            { value: 'swap', label: MODE_LABEL.swap() },
            { value: 'transfer', label: MODE_LABEL.transfer() },
            { value: 'reward', label: MODE_LABEL.reward() },
          ]}
        />
      )}
      <p className="text-[12.5px] text-dim">
        {f.mode === 'swap'
          ? `${t('carteira-cripto-nota-troca')}${brazil ? ` ${t('carteira-cripto-nota-troca-br')}` : ''}`
          : f.mode === 'transfer'
            ? t('carteira-cripto-nota-transferencia')
            : t('carteira-cripto-nota-recebimento')}
      </p>

      <div className="grid gap-4 sm:grid-cols-2">
        <Field label={t('carteira-col-data')} error={show(errors.date)}>
          <DateInput value={f.date} onValueChange={(v) => set('date', v)} />
        </Field>
        {f.mode === 'transfer' ? (
          assetField(t('carteira-ativo'), f.assetId, 'assetId')
        ) : (
          <Field label={t('carteira-cripto-conta')} error={show(errors.account)}>
            <AccountSelect
              accounts={accounts}
              value={accountId}
              onChange={(v) => set('accountId', v)}
            />
          </Field>
        )}

        {f.mode === 'swap' ? (
          <>
            {assetField(t('carteira-cripto-entrega'), f.assetId, 'assetId')}
            <Field label={t('carteira-cripto-qtd-entregue')} error={show(errors.quantity)}>
              <DecimalInput value={f.quantity} onValueChange={(v) => set('quantity', v)} />
            </Field>
            {assetField(t('carteira-cripto-recebe'), f.toAssetId, 'toAssetId')}
            <Field label={t('carteira-cripto-qtd-recebida')} error={show(errors.toQuantity)}>
              <DecimalInput value={f.toQuantity} onValueChange={(v) => set('toQuantity', v)} />
            </Field>
            {valueField}
            <MoreOptions defaultOpen={Boolean(f.fees)}>
              <Field label={t('carteira-cripto-taxa')} hint={t('carteira-cripto-taxa-dica')}>
                <MoneyInput value={f.fees} onValueChange={(v) => set('fees', v)} currency={base} />
              </Field>
            </MoreOptions>
          </>
        ) : null}

        {f.mode === 'transfer' ? (
          <>
            <Field label={t('carteira-cripto-conta-origem')} error={show(errors.account)}>
              <AccountSelect
                accounts={accounts}
                value={accountId}
                onChange={(v) => set('accountId', v)}
              />
            </Field>
            <Field label={t('carteira-cripto-conta-destino')} error={show(errors.toAccount)}>
              <AccountSelect
                accounts={accounts.filter((a) => a.id !== accountId)}
                value={f.toAccountId}
                onChange={(v) => set('toAccountId', v)}
              />
            </Field>
            <Field label={t('carteira-cripto-qtd-enviada')} error={show(errors.quantity)}>
              <DecimalInput value={f.quantity} onValueChange={(v) => set('quantity', v)} />
            </Field>
            <Field
              label={t('carteira-cripto-qtd-chegou')}
              error={show(errors.toQuantity)}
              hint={t('carteira-cripto-qtd-chegou-dica')}
            >
              <DecimalInput value={f.toQuantity} onValueChange={(v) => set('toQuantity', v)} />
            </Field>
          </>
        ) : null}

        {f.mode === 'reward' ? (
          <>
            {assetField(t('carteira-ativo'), f.assetId, 'assetId')}
            <Field label={t('carteira-cripto-origem')}>
              <Select
                aria-label={t('carteira-cripto-origem')}
                value={f.kind}
                onValueChange={(v) => set('kind', REWARD_KINDS.find((k) => k === v) ?? 'reward')}
                options={[
                  { value: 'staking', label: t('carteira-cripto-staking') },
                  { value: 'airdrop', label: t('carteira-cripto-airdrop') },
                  { value: 'mining', label: t('carteira-cripto-mineracao') },
                  { value: 'reward', label: t('carteira-cripto-outro') },
                ]}
              />
            </Field>
            <Field label={t('carteira-cripto-qtd-recebida')} error={show(errors.quantity)}>
              <DecimalInput value={f.quantity} onValueChange={(v) => set('quantity', v)} />
            </Field>
            {valueField}
          </>
        ) : null}

        <Field label={t('carteira-observacoes')} className="sm:col-span-2">
          <Input value={f.notes} onChange={(e) => set('notes', e.target.value)} />
        </Field>
      </div>

      <FormError error={mutation.error} />

      <div className="flex justify-end gap-2 border-t border-line pt-3">
        <DialogClose asChild>
          <Button variant="ghost">{t('comum-cancelar')}</Button>
        </DialogClose>
        <Button
          type="submit"
          variant="primary"
          loading={mutation.isPending}
          disabled={submitted && invalid}
        >
          {editing
            ? t('carteira-salvar-alteracoes')
            : f.mode === 'swap'
              ? t('carteira-cripto-registrar-troca')
              : f.mode === 'transfer'
                ? t('carteira-cripto-registrar-transferencia')
                : t('carteira-cripto-registrar-recebimento')}
        </Button>
      </div>
    </form>
  );
}

export function CryptoOpDialog(props: CryptoOpDialogProps) {
  const editing = props.editing ?? null;
  // The other leg of a swap or of a transfer being edited: same day, same link.
  const paired = Boolean(editing?.link_id) && cryptoOpMode(editing?.kind) !== 'reward';
  const sameDay = useLinkedTrades(paired && editing ? editing.date : null);
  const other = paired
    ? sameDay.data?.find((x) => x.link_id === editing?.link_id && x.id !== editing?.id)
    : undefined;
  const ready = !paired || other !== undefined || sameDay.isError;
  return (
    <Dialog
      open={props.open}
      onOpenChange={props.onOpenChange}
      title={t('carteira-cripto-titulo')}
      description={t('carteira-cripto-descricao')}
      size="lg"
      index="06"
    >
      {props.open && ready ? (
        <CryptoOpForm key={editing?.id ?? 'new'} {...props} other={other} />
      ) : null}
    </Dialog>
  );
}
