/**
 * Where the crypto of each account is held, for the tax (`tax.crypto_custody`): an institution
 * in Brazil, an institution abroad or the person's own wallet. An own wallet counts as Brazil
 * (the holder's residence decides), so only "abroad" moves the sales to the yearly summary of
 * investments abroad. While nothing is chosen the app guesses by the account's currency and
 * marks the account as still to be confirmed. An account abroad or in an own wallet also
 * keeps here what the DeCripto file asks about it (`DecriptoProviderFields`).
 */
import { useState } from 'react';

import type { CryptoCustody } from '@/api/generated/CryptoCustody';
import type { CryptoPlace } from '@/api/generated/CryptoPlace';
import { useCryptoCustody, useDecriptoProviders, useSetCryptoCustody } from '@/api/hooks/tax';
import { Button } from '@/design/components';
import { InlineError, Segmented } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';

import { DecriptoProviderFields } from './DecriptoProviderFields';

type Choice = 'auto' | CryptoPlace;

const PLACE_LABEL: Record<CryptoPlace, () => string> = {
  brazil: () => t('ir-cripto-brasil'),
  abroad: () => t('ir-cripto-exterior'),
  self_custody: () => t('ir-cripto-carteira-propria'),
};

/** Accounts that hold crypto, with their place for the tax. */
export function useCryptoAccounts(): CryptoCustody[] {
  return (useCryptoCustody().data ?? []).filter((a) => a.has_crypto);
}

export function CryptoCustodyPicker() {
  const accounts = useCryptoAccounts();
  const setCustody = useSetCryptoCustody();
  const providers = useDecriptoProviders().data ?? [];
  const [open, setOpen] = useState<string | null>(null);
  if (accounts.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      <p className="text-[12px] text-dim">{t('ir-cripto-custodia-dica')}</p>
      {accounts.map((a) => {
        const value: Choice = a.chosen ? a.place : 'auto';
        // Only an account outside a Brazilian provider has data for the DeCripto file.
        const provider = providers.find(
          (p) => p.account_id === a.account_id && p.place === a.place,
        );
        return (
          <div key={a.account_id} className="flex flex-col gap-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-[13px]">
                {a.name} <span className="text-dim">· {a.currency}</span>
                {a.chosen ? null : (
                  <span className="ml-2 text-[12px] text-warning">{t('ir-cripto-confirmar')}</span>
                )}
              </span>
              <Segmented<Choice>
                size="sm"
                label={t('ir-cripto-custodia-de', { conta: a.name })}
                value={value}
                onChange={(v) =>
                  setCustody.mutate({
                    account_id: a.account_id,
                    ...(v === 'auto' ? {} : { place: v }),
                  })
                }
                options={[
                  {
                    value: 'auto',
                    label: t('ir-cripto-custodia-auto', {
                      lugar: a.currency === 'BRL' ? t('ir-cripto-brasil') : t('ir-cripto-exterior'),
                    }),
                  },
                  { value: 'brazil', label: PLACE_LABEL.brazil() },
                  { value: 'abroad', label: PLACE_LABEL.abroad() },
                  { value: 'self_custody', label: PLACE_LABEL.self_custody() },
                ]}
              />
            </div>
            {provider ? (
              <div className="flex flex-col gap-2">
                <div>
                  <Button
                    variant="ghost"
                    size="sm"
                    aria-expanded={open === a.account_id}
                    aria-label={t('ir-decripto-prestadora-de', { conta: a.name })}
                    onClick={() => setOpen(open === a.account_id ? null : a.account_id)}
                  >
                    {t('ir-decripto-prestadora-abrir')}
                    <span className={provider.ready ? 'ml-2 text-dim' : 'ml-2 text-warning'}>
                      {provider.ready
                        ? t('ir-decripto-prestadora-completos')
                        : t('ir-decripto-prestadora-faltam')}
                    </span>
                  </Button>
                </div>
                {open === a.account_id ? (
                  <DecriptoProviderFields
                    key={provider.place}
                    provider={provider}
                    className="rounded-card border border-line p-3"
                  />
                ) : null}
              </div>
            ) : null}
          </div>
        );
      })}
      <InlineError error={setCustody.error} />
    </div>
  );
}
