import { describe, expect, it } from 'vitest';
import { fixesOnEngine, isTypedOnEngine, runsOnEngine } from '../engine-requests.mts';
import { LOGIC_ENGINE_RULES } from './logic-engine-rules.mts';

const rules = new Map(LOGIC_ENGINE_RULES);

describe('logic rules on the engine', () => {
  it('runs naming-convention on the engine unless an option needs types or usage', () => {
    const plain = { selector: 'variable', format: ['camelCase'] };
    expect(runsOnEngine(['nitpicker/naming-convention', ['error', plain]])).toBe(true);
    expect(
      runsOnEngine(['nitpicker/naming-convention', ['error', { ...plain, types: ['boolean'] }]]),
    ).toBe(false);
    expect(
      runsOnEngine(['nitpicker/naming-convention', ['error', { ...plain, modifiers: ['unused'] }]]),
    ).toBe(false);
  });

  it('hands every option of the wrapped rules to the engine as JSON', () => {
    const naming = rules.get('naming-convention')?.facts?.('a.ts', [{ selector: 'default' }], {
      root: '/',
      environment: {},
    });
    const magic = rules.get('no-magic-numbers')?.facts?.('a.ts', [{ ignore: [1] }], {
      root: '/',
      environment: {},
    });
    expect(naming).toEqual({ options: '[{"selector":"default"}]' });
    expect(magic).toEqual({ options: '{"ignore":[1]}' });
  });

  it.each(['simpler-boolean-logic', 'shorter-boolean-logic'])(
    'runs %s on the typed engine pass, fixes included',
    (name) => {
      expect(runsOnEngine([`nitpicker/${name}`, 'error'])).toBe(true);
      expect(isTypedOnEngine(`nitpicker/${name}`)).toBe(true);
      expect(fixesOnEngine(`nitpicker/${name}`)).toBe(true);
    },
  );
});
