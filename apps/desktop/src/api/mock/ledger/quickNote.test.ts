import { describe, expect, it } from 'vitest';

import { parseNote, sniffNote } from './quickNote';

describe('quick note mock parser (mirror of import/quick_note.rs)', () => {
  it('reads the same formats as the core', () => {
    const p = parseNote(
      '2026-11-18;12,50;Padoca\n7.90 cafe #trabalho\n+ 150 venda @carteira\nR$ 1.234,56 geladeira\n25/11 30 feira\nlanche 8,5\n19/11/2026;+40;reembolso\ncomprar pao\n',
      '2026-11-20',
    );
    expect(p.lines.map((l) => [l.line, l.date, l.amount, l.description])).toEqual([
      [1, '2026-11-18', -1250, 'Padoca'],
      [2, '2026-11-20', -790, 'cafe'],
      [3, '2026-11-20', 15000, 'venda'],
      [4, '2026-11-20', -123456, 'geladeira'],
      [5, '2026-11-25', -3000, 'feira'],
      [6, '2026-11-20', -850, 'lanche'],
      [7, '2026-11-19', 4000, 'reembolso'],
    ]);
    expect(p.lines[1]!.tags).toEqual(['trabalho']);
    expect(p.lines[2]!.account).toBe('carteira');
    expect(p.unread.map((u) => u.line)).toEqual([8]);
    expect(sniffNote('n.txt', '12,50 padaria', '2026-11-20')).toBe(1);
    expect(sniffNote('n.csv', '12,50 padaria', '2026-11-20')).toBeNull();
    expect(sniffNote('n.txt', 'pao\nleite\n3 ovos', '2026-11-20')).toBeNull();
  });
});
