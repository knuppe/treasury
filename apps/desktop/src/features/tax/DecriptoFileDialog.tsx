/**
 * The DeCripto file of a month in the Receita Federal's layout (`tax.decripto_file`): one
 * text file per layout (operations at a provider abroad; operations with no provider), saved
 * where the person chooses, the operations the app could not write (to be typed into e-CAC)
 * and the account data the layout asks for. The file is plain text outside the vault, and the
 * app does not validate it against the Coleta Nacional system: the dialog says both.
 */
import { isTauri } from '@/api/client';
import type { DecriptoFile } from '@/api/generated/DecriptoFile';
import type { DecriptoLayout } from '@/api/generated/DecriptoLayout';
import type { DecriptoSkipped } from '@/api/generated/DecriptoSkipped';
import { useDecriptoFiles, useDecriptoProviders, useSaveDecriptoFile } from '@/api/hooks/tax';
import { Button, Dialog, Icon, TechTable, toast } from '@/design/components';
import { Notice } from '@/features/portfolio/components/States';
import { QueryState, SectionTitle } from '@/features/transactions/ui/controls';
import { t } from '@/i18n';
import { tRich } from '@/features/settings/richText';
import { formatDate, formatMonthLong } from '@/lib/format';
import { chooseSavePath } from '@/lib/saveDialog';

import { DecriptoProviderFields } from './DecriptoProviderFields';

const LAYOUT_LABEL: Record<DecriptoLayout, () => string> = {
  provider_abroad: () => t('ir-decripto-arquivo-exterior'),
  no_provider: () => t('ir-decripto-arquivo-sem-prestadora'),
};

export function DecriptoFileDialog({
  month,
  memberId,
  onClose,
}: {
  month: string;
  memberId: string | null;
  onClose: () => void;
}) {
  const args = { month, ...(memberId ? { member_id: memberId } : {}) };
  const query = useDecriptoFiles(args);
  const providers = useDecriptoProviders().data ?? [];
  const save = useSaveDecriptoFile();
  const data = query.data?.month === month ? query.data : null;

  const saveFile = async (f: DecriptoFile) => {
    try {
      // Outside the app (browser, demo mode) there is no system dialog.
      const path = isTauri()
        ? await chooseSavePath(t('ir-decripto-arquivo-salvar-titulo'), f.file_name, [
            { name: 'TXT', extensions: ['txt'] },
          ])
        : `~/Documents/${f.file_name}`;
      if (!path) return;
      const r = await save.mutateAsync({ ...args, layout: f.layout, path });
      toast({
        tone: 'warning',
        title: t('ir-decripto-arquivo-salvo'),
        description: t('ir-decripto-arquivo-salvo-texto', { caminho: r.path }),
      });
    } catch (e) {
      toast({
        tone: 'error',
        title: t('ir-decripto-arquivo-erro'),
        description: e instanceof Error ? e.message : String(e),
      });
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(o) => (!o ? onClose() : undefined)}
      size="lg"
      title={t('ir-decripto-arquivo-titulo', { mes: formatMonthLong(month) })}
      description={t('ir-decripto-arquivo-descricao')}
      footer={
        <Button variant="ghost" onClick={onClose}>
          {t('comum-voltar')}
        </Button>
      }
    >
      <div className="@container flex flex-col gap-4">
        <Notice title={t('ir-decripto-arquivo-nota', { versao: data?.layout_version ?? '1.01' })} />
        <p
          role="note"
          className="flex items-start gap-2 rounded-card border border-warning/60 bg-warning/5 px-3 py-2 text-[13px] text-warning"
        >
          <Icon name="alert" size={14} className="mt-0.5 shrink-0" />
          <span>{tRich('ajustes-exportar-aviso', {})}</span>
        </p>
        <QueryState
          loading={query.isPending}
          error={query.error}
          onRetry={() => void query.refetch()}
          label={t('ir-decripto-arquivo-carregando')}
        >
          {data ? (
            <div className="flex flex-col gap-4">
              {data.files.length === 0 ? (
                <p className="text-[13px] text-warning">{t('ir-decripto-arquivo-vazio')}</p>
              ) : (
                <ul className="flex flex-col gap-2">
                  {data.files.map((f) => (
                    <li
                      key={f.layout}
                      className="flex flex-wrap items-center justify-between gap-3 rounded-card border border-line px-3 py-2.5"
                    >
                      <span className="flex min-w-0 flex-col">
                        <span className="text-[13px]">{LAYOUT_LABEL[f.layout]()}</span>
                        <span className="num text-[12px] break-all text-dim">
                          {f.file_name} · {t('ir-decripto-arquivo-registros', { n: f.lines })}
                        </span>
                      </span>
                      <Button
                        variant="primary"
                        size="sm"
                        loading={save.isPending && save.variables?.layout === f.layout}
                        icon={<Icon name="arrowDown" size={12} />}
                        aria-label={t('ir-decripto-arquivo-salvar-de', { arquivo: f.file_name })}
                        onClick={() => void saveFile(f)}
                      >
                        {t('ir-decripto-arquivo-salvar')}
                      </Button>
                    </li>
                  ))}
                </ul>
              )}
              {data.skipped.length > 0 ? (
                <div className="flex flex-col gap-2">
                  <SectionTitle>{t('ir-decripto-arquivo-fora-titulo')}</SectionTitle>
                  <p className="text-[12.5px] text-dim">{t('ir-decripto-arquivo-fora-texto')}</p>
                  <TechTable<DecriptoSkipped>
                    label={t('ir-decripto-arquivo-fora-de')}
                    prefsId="DeCripto fora do arquivo"
                    dense
                    rows={data.skipped}
                    getRowId={(s) => s.trade_id}
                    columns={[
                      {
                        key: 'date',
                        header: t('ir-data'),
                        cell: (s) => <span className="num">{formatDate(s.date)}</span>,
                      },
                      { key: 'kind', header: t('ir-decripto-col-tipo'), cell: (s) => s.kind_label },
                      {
                        key: 'account',
                        header: t('ir-decripto-col-conta'),
                        cell: (s) => s.account,
                      },
                      { key: 'asset', header: t('ir-decripto-col-cripto'), cell: (s) => s.asset },
                      {
                        key: 'reason',
                        header: t('ir-decripto-arquivo-col-motivo'),
                        cell: (s) => <span className="whitespace-normal">{s.reason_label}</span>,
                      },
                    ]}
                  />
                </div>
              ) : null}
            </div>
          ) : null}
        </QueryState>
        {providers.length > 0 ? (
          <div className="flex flex-col gap-3 border-t border-line pt-3">
            <SectionTitle>{t('ir-decripto-arquivo-contas-titulo')}</SectionTitle>
            <p className="text-[12.5px] text-dim">{t('ir-decripto-arquivo-contas-texto')}</p>
            {providers.map((p) => (
              <DecriptoProviderFields
                key={`${p.account_id}:${p.place}`}
                provider={p}
                className="rounded-card border border-line p-3"
              />
            ))}
          </div>
        ) : null}
      </div>
    </Dialog>
  );
}
