import { describe, expect, it } from 'vitest';

import { cloudService } from './cloudFolder';

describe('cloudService', () => {
  it('recognizes the synced folders and leaves local ones alone', () => {
    expect(cloudService('/Users/x/Library/Mobile Documents/com~apple~CloudDocs/Inbox')).toBe(
      'iCloud Drive',
    );
    expect(cloudService('/Users/x/Library/CloudStorage/GoogleDrive-x@example.com/Meu Drive')).toBe(
      'Google Drive',
    );
    expect(cloudService('/Users/x/Library/CloudStorage/OneDrive-Pessoal/Treasury')).toBe(
      'OneDrive',
    );
    expect(cloudService('/Users/x/Dropbox/Treasury')).toBe('Dropbox');
    expect(cloudService('C:\\Users\\x\\OneDrive - Empresa\\Treasury')).toBe('OneDrive');
    expect(cloudService('/Users/x/Library/CloudStorage/Nuvemzinha-conta/Treasury')).toBe(
      'Nuvemzinha',
    );
    expect(cloudService('')).toBeNull();
    expect(cloudService('~/Treasury/Inbox')).toBeNull();
    expect(cloudService('/Users/x/Documents/Dropboxes')).toBeNull();
  });
});
