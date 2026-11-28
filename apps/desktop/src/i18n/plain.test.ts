/**
 * Plain wording: a message with a `.simples` attribute uses it while the plain wording is on;
 * every other message, and every message while it is off, keeps its usual text.
 */
import { afterEach, describe, expect, it } from 'vitest';

import { applyLocale, isPlainText, setPlainText, t } from '.';

const SOURCES = import.meta.glob<string>('../../../../locales/*/*.ftl', {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** `key` of every message with a `.simples` attribute, per locale. */
function plainKeys(locale: string): Set<string> {
  const keys = new Set<string>();
  for (const [path, src] of Object.entries(SOURCES)) {
    if (!path.includes(`/locales/${locale}/`)) continue;
    let current: string | null = null;
    for (const line of src.split('\n')) {
      if (/^[a-zA-Z]/.test(line)) current = line.split('=')[0]!.trim();
      else if (current && /^\s+\.simples\s*=/.test(line)) keys.add(current);
    }
  }
  return keys;
}

afterEach(async () => {
  setPlainText(false);
  await applyLocale('pt-BR');
});

describe('plain wording', () => {
  it('uses the .simples variant only while it is on', () => {
    expect(isPlainText()).toBe(false);
    expect(t('contas-devido-cartoes')).toBe('Devido nos cartões');
    setPlainText(true);
    expect(t('contas-devido-cartoes')).toBe('A pagar nos cartões');
    // The arguments of the message reach the variant.
    expect(t('contas-saldo-inicial-moeda', { moeda: 'BRL' })).toBe(
      'Quanto há na conta para começar (BRL)',
    );
    // A message without a variant keeps its text.
    expect(t('comum-salvar')).toBe('Salvar');
    setPlainText(false);
    expect(t('contas-devido-cartoes')).toBe('Devido nos cartões');
  });

  it('follows the language', async () => {
    setPlainText(true);
    await applyLocale('en');
    expect(t('contas-devido-cartoes')).toBe('To pay on the cards');
    await applyLocale('es');
    expect(t('contas-devido-cartoes')).toBe('A pagar en las tarjetas');
    // pt-PT without the message falls back to pt-BR, variant included.
    await applyLocale('pt-PT');
    expect(t('contas-devido-cartoes')).toBe('A pagar nos cartões');
  });

  it('screen and tab names have no plain variant: they are the same at every level', () => {
    const named = [...plainKeys('pt-BR')].filter(
      (k) => /^casca-tela-[a-z]+$/.test(k) || /-aba-/.test(k),
    );
    expect(named).toEqual([]);
  });

  it('en and es carry every plain variant of pt-BR; pt-PT has none of its own', () => {
    const base = plainKeys('pt-BR');
    expect(base.size).toBeGreaterThan(0);
    expect([...plainKeys('en')].sort()).toEqual([...base].sort());
    expect([...plainKeys('es')].sort()).toEqual([...base].sort());
    expect([...plainKeys('pt-PT')].filter((k) => !base.has(k))).toEqual([]);
  });
});
