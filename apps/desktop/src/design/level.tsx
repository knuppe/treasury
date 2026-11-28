/**
 * Experience level for the design components (docs/profile.md).
 *
 * Tabs, form sections, table columns and cards declare the level from which they show by
 * default. Below it they fold away in place ("More", "More options", a hidden column, a
 * collapsed card) and stay one click away; nothing is removed. The shell provides the level of
 * whoever is in view; without a provider everything shows, as in the full interface.
 */
import { createContext, useContext, type ReactNode } from 'react';

import type { ProfileLevel } from '@/api/generated/ProfileLevel';

export const LEVEL_RANK: Record<ProfileLevel, number> = {
  iniciante: 0,
  intermediario: 1,
  avancado: 2,
};

/** Does `level` reach `min`? No minimum: always. */
export function atLeast(level: ProfileLevel, min: ProfileLevel | undefined): boolean {
  return !min || LEVEL_RANK[level] >= LEVEL_RANK[min];
}

const LevelContext = createContext<ProfileLevel>('avancado');

export function LevelProvider({ value, children }: { value: ProfileLevel; children: ReactNode }) {
  return <LevelContext.Provider value={value}>{children}</LevelContext.Provider>;
}

/** The level the interface is drawn at (full interface outside the shell). */
export const useUiLevel = () => useContext(LevelContext);
