/**
 * Last period / basis / member / account chosen on Relatórios. Kept in memory for the
 * session so switching tabs (including IR and Saúde, which use their own URL keys) does
 * not drop the shared filter the person already set.
 */
import type { ReportFilters } from './period';

export type SharedReportFilters = Pick<
  ReportFilters,
  'preset' | 'from' | 'to' | 'basis' | 'member' | 'account'
>;

let last: SharedReportFilters | null = null;

/** Remember the shared filters (call while a period-aware view is active). */
export function rememberSharedFilters(f: SharedReportFilters): void {
  last = {
    preset: f.preset,
    from: f.from,
    to: f.to,
    basis: f.basis,
    member: f.member,
    account: f.account,
  };
}

/** Last remembered shared filters, or `null` if none yet this session. */
export function lastSharedFilters(): SharedReportFilters | null {
  return last;
}

/** Merge the remembered shared filters onto `f` (no-op when nothing was remembered). */
export function withSharedFilters(f: ReportFilters): ReportFilters {
  return last ? { ...f, ...last } : f;
}

/** Test helper: clear the session memory. */
export function resetSharedFilters(): void {
  last = null;
}
