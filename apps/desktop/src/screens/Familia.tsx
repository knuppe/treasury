/**
 * 02 · FAMÍLIA: os membros, a renda de cada um (salário, holerites, benefícios, renda informal),
 * as contas e cartões de cada um (os lançamentos herdam o membro) e a previsão da renda da
 * família nos próximos 12 meses e, com a função ligada, a linha da vida de cada membro. Ver
 * docs/income.md, docs/members.md e docs/life-expectancy.md.
 *
 * With two or more members, an invitation leads to the settlement between members
 * (docs/household-settlement.md); once set up, the screen gets the "Acerto" tab.
 */
import { useState } from 'react';
import { Link, useSearchParams } from 'react-router';

import { useMembers, useSettlementSetup } from '@/api/hooks/household';
import { useIncomeSummary } from '@/api/hooks/income';
import { screenMeta } from '@/app/screens';
import {
  Button,
  InstrumentCard,
  LevelTabsList,
  ScreenHeader,
  Tabs,
  TabsContent,
  type LevelTab,
} from '@/design/components';
import { money, usePageContext } from '@/features/companion/pageContext';
import { IncomePanel } from '@/features/income/IncomePanel';
import { FamilyLifeCard } from '@/features/longevity/FamilyLifeCard';
import { SettlementPanel } from '@/features/settlement/SettlementPanel';
import { SettlementSetupDialog } from '@/features/settlement/SettlementSetupDialog';
import { t } from '@/i18n';

const meta = screenMeta('familia');

type Tab = 'membros' | 'acerto';
/** The settlement only shows after its setup, so whoever sees the tab chose it: every level. */
export const FAMILY_TABS: LevelTab<Tab>[] = [
  {
    id: 'membros',
    level: 'iniciante',
    get label() {
      return t('familia-aba-membros');
    },
  },
  {
    id: 'acerto',
    level: 'iniciante',
    get label() {
      return t('familia-aba-acerto');
    },
  },
];

function Members() {
  return (
    <>
      {/* Linha da vida: só com a função ligada (docs/life-expectancy.md). */}
      <FamilyLifeCard />
      <IncomePanel />
    </>
  );
}

/** Before the setup, with two or more people: what the settlement does and the way in. */
function SettlementInvite() {
  const setup = useSettlementSetup().data;
  const active = (useMembers().data ?? []).filter((m) => !m.archived).length;
  const [open, setOpen] = useState(false);
  if (!setup || setup.config || active < 2) return null;
  return (
    <InstrumentCard title={t('familia-acerto-convite-titulo')}>
      <div className="flex flex-col items-start gap-2">
        <p className="text-[13px] text-dim">{t('familia-acerto-convite-texto')}</p>
        <Button size="sm" variant="primary" onClick={() => setOpen(true)}>
          {t('familia-acerto-configurar')}
        </Button>
      </div>
      {open ? <SettlementSetupDialog open onOpenChange={setOpen} setup={setup} /> : null}
    </InstrumentCard>
  );
}

export default function Familia() {
  const s = useIncomeSummary(12).data;
  const setup = useSettlementSetup().data;
  const [params, setParams] = useSearchParams();
  const tab: Tab = params.get('aba') === 'acerto' ? 'acerto' : 'membros';
  const setTab = (id: Tab) => {
    const next = new URLSearchParams(params);
    if (id === 'membros') next.delete('aba');
    else next.set('aba', id);
    setParams(next);
  };
  // Contexto para o agente: a renda de cada membro e a previsão do próximo mês.
  usePageContext({
    screen: 'familia',
    title: `${meta.index} · ${meta.title}`,
    figures: s
      ? {
          next_month_net: money(s.next.net, s.currency),
          last_12m_net: money(s.last_12m.net, s.currency),
        }
      : undefined,
    items: s?.members.map((m) => ({
      id: m.member_id,
      name: m.member_name,
      incomes: m.sources.length,
      next_month_net: money(m.next.net, s.currency),
    })),
  });
  return (
    <div className="flex flex-col gap-5">
      <ScreenHeader
        index={meta.index}
        title={meta.title}
        description={meta.summary}
        actions={
          <Link to="/ajustes?secao=familia" className="label-caps hover:text-fg">
            {t('familia-nome-instituicoes')}
          </Link>
        }
      />
      {setup?.config ? (
        <Tabs value={tab} onValueChange={(v) => setTab(v as Tab)}>
          <LevelTabsList aria-label={t('familia-abas')} tabs={FAMILY_TABS} value={tab} />
          <TabsContent value="membros" className="flex flex-col gap-5">
            <Members />
          </TabsContent>
          <TabsContent value="acerto">
            <SettlementPanel setup={setup} />
          </TabsContent>
        </Tabs>
      ) : (
        <>
          <SettlementInvite />
          <Members />
        </>
      )}
    </div>
  );
}
