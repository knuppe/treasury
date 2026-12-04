import { useState, type ReactNode } from 'react';

import type { ProfileLevel } from '@/api/generated/ProfileLevel';
import { t } from '@/i18n';

import { cx } from '../cx';
import { atLeast, useUiLevel } from '../level';
import { Icon } from './Icon';

export interface FoldOptions {
  /** Text of the toggle (default: "More options"). */
  label?: string;
  /** Level from which the content is always in view, with no toggle (default: full). */
  minLevel?: ProfileLevel;
  /**
   * Folds at every level, the full one included: for a long list of optional parameters that
   * nobody needs in view to get an answer (the consórcio simulator).
   */
  always?: boolean;
  /**
   * Starts open, and opens when it turns true: pass it when something inside already holds a
   * value (editing, a filter in use) or an error, so nothing filled in stays out of sight.
   */
  defaultOpen?: boolean;
  /** Classes of the toggle (for instance the span in a form grid). */
  className?: string;
  /**
   * When it changes, the fold goes back to `defaultOpen`: a dialog that stays mounted passes
   * the record it shows, so each one starts folded or open on its own merits.
   */
  resetKey?: string | number | null;
}

export interface Fold {
  /** The content stays out of the page for now. */
  hidden: boolean;
  /** The toggle, or nothing at a level that sees the content anyway. */
  toggle: ReactNode;
}

/**
 * Fold for what most people do not need (docs/profile.md): the advanced fields of a form, the
 * extra filters of a list, the secondary actions of a screen. At the level given the content is
 * simply there; below it, it waits behind a toggle in the same place. The hook serves layouts
 * where the folded pieces sit in more than one place; `MoreOptions` covers the usual case.
 */
export function useFold({
  label,
  minLevel = 'avancado',
  always = false,
  defaultOpen = false,
  className,
  resetKey = null,
}: FoldOptions = {}): Fold {
  const level = useUiLevel();
  const [open, setOpen] = useState(defaultOpen);
  const [seen, setSeen] = useState({ key: resetKey, defaultOpen });
  if (seen.key !== resetKey) {
    // Another record: back to how this one should start.
    setSeen({ key: resetKey, defaultOpen });
    setOpen(defaultOpen);
  } else if (seen.defaultOpen !== defaultOpen) {
    // Something inside gained a value or an error: show it. It never closes by itself.
    setSeen({ key: resetKey, defaultOpen });
    if (defaultOpen) setOpen(true);
  }
  if (!always && atLeast(level, minLevel)) return { hidden: false, toggle: null };
  return {
    hidden: !open,
    toggle: (
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className={cx('more-toggle', className)}
      >
        <Icon name={open ? 'chevronDown' : 'chevronRight'} size={12} />
        {label ?? t('componentes-mais-opcoes')}
      </button>
    ),
  };
}

export interface MoreOptionsProps extends FoldOptions {
  children: ReactNode;
}

/**
 * The toggle followed by the folded content, rendered as siblings so the content keeps its
 * place in the grid or row around it.
 */
export function MoreOptions({ children, ...options }: MoreOptionsProps) {
  const fold = useFold(options);
  return (
    <>
      {fold.toggle}
      {fold.hidden ? null : children}
    </>
  );
}
