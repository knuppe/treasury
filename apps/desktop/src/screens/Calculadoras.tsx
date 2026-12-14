/**
 * 16 · CALCULADORAS: contas soltas para testar uma ideia sem mexer no cofre (docs/calculators.md):
 * juros compostos, viver de renda, à vista × parcelado e alugar × comprar. As taxas de referência
 * oficiais (juro básico, CDI, inflação de 12 meses, poupança) aparecem com a data e só entram
 * num campo quando a pessoa pede. In a vault set to Brazil there is a fifth tab, consórcio ×
 * invest × finance, whose account lives in the core.
 *
 * Estado na URL: `?aba=` (juros | renda | parcelado | aluguel | consorcio).
 */
import { useMemo } from 'react';
import { useSearchParams } from 'react-router';

import { useCountryFeatures } from '@/api/hooks/country';

import { screenMeta } from '@/app/screens';
import { ScreenHeader, Tabs, TabsContent, TabsList, TabsTrigger } from '@/design/components';
import {
  CompoundCalculator,
  IncomeCalculator,
  InstallmentsCalculator,
  RentBuyCalculator,
} from '@/features/calculators/Calculators';
import { ConsortiumCalculator } from '@/features/calculators/Consortium';
import { ReferencesPanel, useRateReferences } from '@/features/calculators/shared';
import { usePageContext } from '@/features/companion/pageContext';
import { t } from '@/i18n';

const meta = screenMeta('calculadoras');

export const CALC_TABS = [
  { id: 'juros', label: 'calc-aba-juros' },
  { id: 'renda', label: 'calc-aba-renda' },
  { id: 'parcelado', label: 'calc-aba-parcelado' },
  { id: 'aluguel', label: 'calc-aba-aluguel' },
  { id: 'consorcio', label: 'calc-aba-consorcio' },
] as const;

/** Tabs that only exist in a vault set to Brazil. */
const BR_ONLY_TABS: ReadonlySet<string> = new Set(['consorcio']);

export default function Calculadoras() {
  const [params, setParams] = useSearchParams();
  const brazil = useCountryFeatures().br_credit_rates;
  const tabs = useMemo(
    () => (brazil ? CALC_TABS : CALC_TABS.filter((tb) => !BR_ONLY_TABS.has(tb.id))),
    [brazil],
  );
  const tab = tabs.some((tb) => tb.id === params.get('aba')) ? params.get('aba')! : 'juros';
  const refs = useRateReferences().data;
  usePageContext({ screen: 'calculadoras', title: `${meta.index} · ${meta.title}`, view: tab });
  return (
    <div className="flex flex-col gap-6">
      <ScreenHeader
        index={meta.index}
        title={meta.title}
        description={brazil ? t('calc-resumo-br') : meta.summary}
      />
      <ReferencesPanel refs={refs} />
      <Tabs
        value={tab}
        onValueChange={(v) =>
          setParams((prev) => {
            const next = new URLSearchParams(prev);
            if (v === 'juros') next.delete('aba');
            else next.set('aba', v);
            return next;
          })
        }
      >
        <TabsList aria-label={t('calc-secoes')}>
          {tabs.map((tb) => (
            <TabsTrigger key={tb.id} value={tb.id}>
              {t(tb.label)}
            </TabsTrigger>
          ))}
        </TabsList>
        <TabsContent value="juros">
          <CompoundCalculator refs={refs} />
        </TabsContent>
        <TabsContent value="renda">
          <IncomeCalculator refs={refs} />
        </TabsContent>
        <TabsContent value="parcelado">
          <InstallmentsCalculator refs={refs} />
        </TabsContent>
        <TabsContent value="aluguel">
          <RentBuyCalculator refs={refs} />
        </TabsContent>
        {brazil ? (
          <TabsContent value="consorcio">
            <ConsortiumCalculator refs={refs} />
          </TabsContent>
        ) : null}
      </Tabs>
      <p className="text-[12px] text-dim">{t('calc-aviso')}</p>
    </div>
  );
}
