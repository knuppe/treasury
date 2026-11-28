/**
 * Sidebar footer: the interface mode of whoever is in view (docs/profile.md), one click away.
 * Same setting as Settings › Profile; the wording follows the mode unless it was chosen by hand.
 */
import type { ProfileLevel } from '@/api/generated/ProfileLevel';
import { useProfile, useSetProfile } from '@/api/hooks/profile';
import { Select } from '@/design/components';
import { t } from '@/i18n';

import { LEVEL_LABEL, levelChange, LEVELS } from './profile';
import { useViewAs } from './viewAs';

export function ModeSelect() {
  const { memberId } = useViewAs();
  const profile = useProfile(memberId).data;
  const save = useSetProfile();
  if (!profile) return null;
  return (
    <div className="flex items-center justify-between gap-2">
      <span className="label-caps" aria-hidden>
        {t('casca-modo')}
      </span>
      <Select
        aria-label={t('casca-modo-interface')}
        className="h-8 w-[136px]"
        value={profile.level}
        disabled={save.isPending}
        onValueChange={(level) =>
          save.mutate({
            ...levelChange(profile, level as ProfileLevel),
            ...(memberId ? { member_id: memberId } : {}),
          })
        }
        options={LEVELS.map((l) => ({ value: l, label: LEVEL_LABEL[l] }))}
      />
    </div>
  );
}
