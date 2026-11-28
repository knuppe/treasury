/**
 * Experience level in the interface (docs/profile.md): the profile decides what shows by
 * default; the rest stays one click away ("More screens", "More", "More options"). While the
 * profile loads, the full level applies (nothing vanishes for someone who already uses the app).
 */
import type { ProfileLevel } from '@/api/generated/ProfileLevel';
import type { ProfileTone } from '@/api/generated/ProfileTone';
import type { UserProfile } from '@/api/generated/UserProfile';
import { useProfile } from '@/api/hooks/profile';
import { atLeast, LEVEL_RANK } from '@/design/level';
import { t } from '@/i18n';

import { useViewAs } from './viewAs';

export { atLeast, LEVEL_RANK };

export const LEVELS: readonly ProfileLevel[] = ['iniciante', 'intermediario', 'avancado'];

export const LEVEL_LABEL: Record<ProfileLevel, string> = {
  get iniciante() {
    return t('casca-nivel-iniciante');
  },
  get intermediario() {
    return t('casca-nivel-intermediario');
  },
  get avancado() {
    return t('casca-nivel-avancado');
  },
};

export const LEVEL_DESCRIPTION: Record<ProfileLevel, string> = {
  get iniciante() {
    return t('casca-nivel-iniciante-dica');
  },
  get intermediario() {
    return t('casca-nivel-intermediario-dica');
  },
  get avancado() {
    return t('casca-nivel-avancado-dica');
  },
};

/** The wording that goes with each level until the person picks another one. */
export const LEVEL_TONE: Record<ProfileLevel, ProfileTone> = {
  iniciante: 'simples',
  intermediario: 'equilibrado',
  avancado: 'tecnico',
};

/**
 * What to save when the person picks a level: the wording follows the level while it is still
 * the one that came with the previous level; a wording chosen by hand stays.
 */
export function levelChange(
  profile: Pick<UserProfile, 'level' | 'tone'>,
  level: ProfileLevel,
): { level: ProfileLevel; tone?: ProfileTone } {
  const followed = profile.tone === LEVEL_TONE[profile.level];
  return followed && LEVEL_TONE[level] !== profile.tone
    ? { level, tone: LEVEL_TONE[level] }
    : { level };
}

/** Current level: the member in view ("View as") or the family (full while it loads). */
export function useLevel(): ProfileLevel {
  const { memberId } = useViewAs();
  return useProfile(memberId).data?.level ?? 'avancado';
}
