import { useState, type ReactNode } from 'react';

import type { ProfileLevel } from '@/api/generated/ProfileLevel';
import { t } from '@/i18n';

import { cx } from '../cx';
import { atLeast, useUiLevel } from '../level';
import { Icon } from './Icon';
import { TabsList, TabsTrigger } from './Tabs';

export interface LevelTab<Id extends string = string> {
  id: Id;
  label: ReactNode;
  /**
   * Level from which the tab sits in the bar. Below it the tab waits under "More", at the end
   * of the bar. Required on purpose: a new tab cannot be added without deciding who sees it.
   */
  level: ProfileLevel;
  /** Native tooltip of the tab. */
  title?: string;
}

/** The tabs in the bar at `level`. A bar is never empty: with none at the level, all show. */
export function primaryTabs<T extends Pick<LevelTab, 'level'>>(
  tabs: readonly T[],
  level: ProfileLevel,
): readonly T[] {
  const primary = tabs.filter((tab) => atLeast(level, tab.level));
  return primary.length ? primary : tabs;
}

export interface LevelTabsListProps<Id extends string> {
  tabs: readonly LevelTab<Id>[];
  /** The active tab: it shows in the bar even when its place is under "More". */
  value: string;
  'aria-label': string;
  className?: string;
}

/**
 * Tab bar that follows the experience level (docs/profile.md): the tabs of the level, then
 * "More", which opens the others in place and in their usual order. A tab opened by a link,
 * the search or the agent shows as active even when it belongs under "More".
 */
export function LevelTabsList<Id extends string>({
  tabs,
  value,
  className,
  ...rest
}: LevelTabsListProps<Id>) {
  const level = useUiLevel();
  const [open, setOpen] = useState(false);
  const primary = primaryTabs(tabs, level);
  const folded = tabs.length - primary.length;
  const shown = open ? tabs : tabs.filter((tab) => primary.includes(tab) || tab.id === value);
  return (
    <TabsList className={className} {...rest}>
      {shown.map((tab) => (
        <TabsTrigger key={tab.id} value={tab.id} title={tab.title}>
          {tab.label}
        </TabsTrigger>
      ))}
      {folded ? (
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen((o) => !o)}
          className={cx('tab-trigger tab-more')}
        >
          {open ? t('componentes-menos') : t('componentes-mais')}
          <Icon name={open ? 'chevronLeft' : 'chevronRight'} size={12} />
        </button>
      ) : null}
    </TabsList>
  );
}
