/**
 * Does a folder look cloud-synced? (docs/inbox.md: the Inbox folder may be one the phone also
 * reaches.) Returns the service's name for the privacy notice, or `null` for a local folder.
 */
const SERVICES: [RegExp, string][] = [
  [/(^|[\\/])Library[\\/]Mobile Documents([\\/]|$)/i, 'iCloud Drive'],
  [/(^|[\\/])iCloud ?Drive([\\/]|$)/i, 'iCloud Drive'],
  [/(^|[\\/])Library[\\/]CloudStorage[\\/]GoogleDrive/i, 'Google Drive'],
  [/(^|[\\/])Library[\\/]CloudStorage[\\/]OneDrive/i, 'OneDrive'],
  [/(^|[\\/])Library[\\/]CloudStorage[\\/]Dropbox/i, 'Dropbox'],
  [/(^|[\\/])Library[\\/]CloudStorage[\\/]Box/i, 'Box'],
  [/(^|[\\/])Dropbox( \([^)]*\))?([\\/]|$)/i, 'Dropbox'],
  [/(^|[\\/])(Google Drive|My Drive|Meu Drive|GoogleDrive)([\\/]|$)/i, 'Google Drive'],
  [/(^|[\\/])OneDrive( - [^\\/]*)?([\\/]|$)/i, 'OneDrive'],
];

export function cloudService(path: string): string | null {
  const p = path.trim();
  if (!p) return null;
  for (const [re, name] of SERVICES) if (re.test(p)) return name;
  // Any other provider under macOS's File Provider folder.
  const m = /(^|[\\/])Library[\\/]CloudStorage[\\/]([^\\/-]+)/i.exec(p);
  return m ? m[2]! : null;
}
