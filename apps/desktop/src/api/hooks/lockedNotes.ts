/**
 * Notes taken in the quick window with the vault locked (`quick.note`, `quick.waiting`,
 * docs/quick-entry.md). The core keeps them in a local box outside the vault and answers only
 * with how many are waiting; they reach the Inbox once the vault is unlocked. The count lives
 * under the vault keys, so locking (which forgets every financial query) keeps it.
 */
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { call } from '@/api/client';
import type { LockedNoteArgs } from '@/api/generated/LockedNoteArgs';
import type { LockedNotesWaiting } from '@/api/generated/LockedNotesWaiting';
import { vaultKeys } from '@/api/vaultQueries';

export const LOCKED_NOTES_KEY = [...vaultKeys.all, 'locked-notes'] as const;

export function useLockedNotesWaiting() {
  return useQuery({
    queryKey: LOCKED_NOTES_KEY,
    queryFn: () => call<LockedNotesWaiting>('quick.waiting'),
  });
}

export function useNoteLocked() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (a: LockedNoteArgs) => call<LockedNotesWaiting>('quick.note', a),
    // Nothing of what was typed stays in the mutation cache.
    gcTime: 0,
    onSuccess: (r) => client.setQueryData(LOCKED_NOTES_KEY, r),
  });
}
