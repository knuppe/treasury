/**
 * Plain wording (docs/profile.md): while the language of whoever is in view is "very simple",
 * messages with a `.simples` variant use it. The tree below is drawn only once the variant is
 * in place and is remounted when it changes, so no text is shown in the wrong wording.
 */
import {
  Fragment,
  useEffect,
  useLayoutEffect,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from 'react';

import { useProfile } from '@/api/hooks/profile';
import { isPlainText, setPlainText, subscribePlainText } from '@/i18n';

import { useViewAs } from './viewAs';

export function PlainTextScope({ children }: { children: ReactNode }) {
  const { memberId } = useViewAs();
  const profile = useProfile(memberId);
  // While another profile loads ("View as"), the wording in use stays.
  const [known, setKnown] = useState<boolean | null>(null);
  const loaded = profile.data ? profile.data.tone === 'simples' : null;
  if (loaded !== null && loaded !== known) setKnown(loaded);
  const want = loaded ?? known ?? false;
  const waiting = loaded === null && known === null && profile.isPending;

  const applied = useSyncExternalStore(subscribePlainText, isPlainText);
  useLayoutEffect(() => {
    if (!waiting) setPlainText(want);
  }, [want, waiting]);
  // Outside the vault (lock screen, another vault) the standard wording applies.
  useEffect(() => () => setPlainText(false), []);
  if (waiting || applied !== want) return null;
  return <Fragment key={want ? 'plain' : 'standard'}>{children}</Fragment>;
}
