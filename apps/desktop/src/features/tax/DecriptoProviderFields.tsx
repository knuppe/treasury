/**
 * What the DeCripto file needs to know about an account outside a Brazilian provider
 * (`tax.decripto_providers`). An exchange abroad: its name, internet address and country, the
 * three fields that end every record of the Receita's layout for a provider abroad. An own
 * wallet: the decentralized platform it operates through, the only other party the app can
 * identify in a record with no provider.
 */
import { useState, type FormEvent } from 'react';

import type { DecriptoProvider } from '@/api/generated/DecriptoProvider';
import { useSetDecriptoProvider } from '@/api/hooks/tax';
import { Button, Field, Input, toast } from '@/design/components';
import { cx } from '@/design/cx';
import { InlineError } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';

export function DecriptoProviderFields({
  provider: p,
  className,
}: {
  provider: DecriptoProvider;
  className?: string;
}) {
  const save = useSetDecriptoProvider();
  const [name, setName] = useState(p.name);
  const [url, setUrl] = useState(p.url ?? '');
  const [country, setCountry] = useState(p.country ?? '');
  const [platform, setPlatform] = useState(p.platform ?? '');
  const abroad = p.place === 'abroad';
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save.mutate(
      abroad
        ? { account_id: p.account_id, name, url, country }
        : { account_id: p.account_id, platform },
      {
        onSuccess: () =>
          toast({
            tone: 'success',
            title: t('ir-decripto-prestadora-salvos'),
            description: p.account,
          }),
      },
    );
  };
  return (
    <form
      onSubmit={submit}
      aria-label={t('ir-decripto-prestadora-de', { conta: p.account })}
      className={cx('flex flex-col gap-2', className)}
    >
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <span className="text-[13px]">{p.account}</span>
        <span className={cx('text-[12px]', p.ready ? 'text-dim' : 'text-warning')}>
          {p.ready ? t('ir-decripto-prestadora-completos') : t('ir-decripto-prestadora-faltam')}
        </span>
      </div>
      {abroad ? (
        <div className="grid gap-2 @min-[620px]:grid-cols-[1fr_1.4fr_7rem]">
          <Field label={t('ir-decripto-prestadora-nome')}>
            <Input value={name} maxLength={60} onChange={(e) => setName(e.target.value)} />
          </Field>
          <Field label={t('ir-decripto-prestadora-endereco')}>
            <Input
              value={url}
              maxLength={80}
              placeholder="https://"
              inputMode="url"
              autoCapitalize="none"
              spellCheck={false}
              onChange={(e) => setUrl(e.target.value)}
            />
          </Field>
          <Field label={t('ir-decripto-prestadora-pais')}>
            <Input
              value={country}
              maxLength={2}
              placeholder="US"
              autoCapitalize="characters"
              spellCheck={false}
              title={t('ir-decripto-prestadora-pais-dica')}
              onChange={(e) => setCountry(e.target.value.toUpperCase())}
            />
          </Field>
        </div>
      ) : (
        <Field
          label={t('ir-decripto-prestadora-plataforma')}
          hint={t('ir-decripto-prestadora-plataforma-dica')}
        >
          <Input value={platform} maxLength={80} onChange={(e) => setPlatform(e.target.value)} />
        </Field>
      )}
      {abroad ? (
        <p className="text-[12px] text-dim">{t('ir-decripto-prestadora-pais-dica')}</p>
      ) : null}
      <InlineError error={save.error} />
      <div>
        <Button type="submit" variant="ghost" size="sm" loading={save.isPending}>
          {t('ir-decripto-prestadora-salvar')}
        </Button>
      </div>
    </form>
  );
}
