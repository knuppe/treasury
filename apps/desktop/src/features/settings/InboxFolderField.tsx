/**
 * The Inbox folder (setting `inbox_folder`, docs/inbox.md): typed or chosen with the system
 * dialog. A folder that looks cloud-synced (iCloud Drive, Dropbox, Google Drive, OneDrive…)
 * shows a privacy notice: the note and the photo pass through the person's own cloud; the vault
 * never leaves the computer. Empty = the default local folder, as before.
 */
import { useState } from 'react';

import { isTauri } from '@/api/client';
import { Button, Field, Input } from '@/design/components';
import { t } from '@/i18n';

import { cloudService } from './cloudFolder';

const DEFAULT = '~/Treasury/Inbox';

async function pickFolder(): Promise<string | null> {
  const { invoke } = await import('@tauri-apps/api/core');
  const path = await invoke<string | string[] | null>('plugin:dialog|open', {
    options: { title: t('ajustes-pref-caixa-pasta'), multiple: false, directory: true },
  });
  return typeof path === 'string' ? path : null;
}

export function InboxFolderField({
  value,
  onSave,
  disabled,
}: {
  value: string;
  onSave: (folder: string) => void;
  disabled?: boolean;
}) {
  const [draft, setDraft] = useState(value);
  // Saved elsewhere (or reset to the default): show the saved value.
  const [saved, setSaved] = useState(value);
  if (saved !== value) {
    setSaved(value);
    setDraft(value);
  }
  const service = cloudService(draft);
  const changed = draft.trim() !== value.trim();
  return (
    <div className="flex flex-col gap-2">
      <Field label={t('ajustes-pref-caixa-pasta')}>
        <Input
          value={draft}
          placeholder={DEFAULT}
          disabled={disabled}
          onChange={(e) => setDraft(e.target.value)}
        />
      </Field>
      <div className="flex flex-wrap gap-2">
        {isTauri() ? (
          <Button
            size="sm"
            variant="secondary"
            disabled={disabled}
            onClick={() =>
              void pickFolder().then((p) => {
                if (p) setDraft(p);
              })
            }
          >
            {t('ajustes-pref-caixa-pasta-escolher')}
          </Button>
        ) : null}
        {changed ? (
          <Button
            size="sm"
            variant="primary"
            disabled={disabled}
            onClick={() => onSave(draft.trim())}
          >
            {t('ajustes-pref-caixa-pasta-salvar')}
          </Button>
        ) : null}
        {value.trim() ? (
          <Button size="sm" variant="ghost" disabled={disabled} onClick={() => onSave('')}>
            {t('ajustes-pref-caixa-pasta-padrao')}
          </Button>
        ) : null}
      </div>
      {service ? (
        <p role="note" className="text-[12px] text-warning">
          {t('ajustes-pref-caixa-nuvem', { servico: service })}
        </p>
      ) : null}
    </div>
  );
}
