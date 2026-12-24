import { describe, expect, it } from 'vitest';
import {
  ACTION_BLOCK_END,
  ACTION_BLOCK_START,
  applyActionReference,
  renderActionReference,
} from '../action-inputs.mts';

const action = {
  inputs: {
    base: { default: '', description: 'The ref to compare with.' },
    jobs: { default: '2', description: `${'word '.repeat(30)}end.` },
  },
  outputs: { report: { description: 'The report folder.' } },
};

describe('the action reference', () => {
  it('lists inputs with their defaults and outputs, wrapped', () => {
    const lines = renderActionReference(action).split('\n');

    expect(lines.slice(0, 3)).toEqual([
      'Inputs:',
      '',
      '- `base` (empty by default): The ref to compare with.',
    ]);
    expect(lines.slice(3, 5)).toEqual([
      `- \`jobs\` (default \`2\`): ${'word '.repeat(15).trimEnd()}`,
      `  ${'word '.repeat(15)}end.`,
    ]);
    expect(lines.slice(-4)).toEqual(['', 'Outputs:', '', '- `report`: The report folder.']);
  });

  it('replaces what stands between the markers', () => {
    const text = `before\n${ACTION_BLOCK_START}\nold\n${ACTION_BLOCK_END}\nafter\n`;

    const applied = applyActionReference(text);

    expect(applied).not.toContain('old\n');
    expect(applied.endsWith(`${ACTION_BLOCK_END}\nafter\n`)).toBe(true);
  });

  it.each([
    ['no start', ACTION_BLOCK_END],
    ['no end', ACTION_BLOCK_START],
    ['the end first', `${ACTION_BLOCK_END}\n${ACTION_BLOCK_START}`],
  ])('refuses a page with %s', (_case, text) => {
    expect(() => applyActionReference(text)).toThrow('must contain the markers');
  });
});
