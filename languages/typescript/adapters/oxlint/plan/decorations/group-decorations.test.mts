import { describe, expect, it } from 'vitest';
import { withReplayDecoration } from '../../../../preset/eslint-plugin/replay/decorations/replay-decoration.mts';
import { replayDecorationsOf } from './group-decorations.mts';

const hinted = withReplayDecoration({}, ({ options, settings }) =>
  options.length === 0
    ? { suffixes: [String(settings['hint'])], holds: 'no-conditions' as const }
    : undefined,
);
const own = withReplayDecoration({}, () => ({
  suffixes: ['own'],
  holds: 'no-conditions' as const,
}));

describe('replay decorations of a config', () => {
  const definitions: Readonly<Record<string, unknown>> = {
    'react-x/purity': hinted,
    'react-x/refs': hinted,
    'react-x/static-components': {},
    'nitpicker/no-null': own,
  };
  const definition = (ruleId: string) => definitions[ruleId];

  it('give each wrapped rule its decoration for the options and settings of the config', () => {
    const rules = {
      'react-x/purity': 'error',
      'react-x/refs': ['error', { strict: true }],
      'react-x/static-components': 'error',
      'nitpicker/no-null': 'error',
    };

    expect(replayDecorationsOf(rules, { settings: { hint: ' Hint.' }, definition })).toEqual({
      'react-x/purity': { suffixes: [' Hint.'], holds: 'no-conditions' },
    });
  });

  it('are absent when no rule has one', () => {
    expect(
      replayDecorationsOf({ 'react-x/static-components': 'error' }, { settings: 1, definition }),
    ).toBe(undefined);
  });
});
