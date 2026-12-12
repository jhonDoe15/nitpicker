import { describe, expect, it } from 'vitest';
import { runsOnEngine } from '../engine-requests.mts';
import { ATOMIC_UPDATES } from './atomic-updates.mts';

describe('require-atomic-updates on the engine', () => {
  it('runs on the engine with or without options', () => {
    expect(runsOnEngine(['nitpicker/require-atomic-updates', 'error'])).toBe(true);
    expect(
      runsOnEngine(['nitpicker/require-atomic-updates', ['error', { allowProperties: true }]]),
    ).toBe(true);
  });

  it('hands the option and the globals the config declares to the engine', () => {
    const facts = ATOMIC_UPDATES.facts?.('a.ts', [{ allowProperties: true }], {
      root: '/',
      environment: {},
      globals: { process: 'readonly', window: 'off', cache: 'writable' },
    });
    expect(facts).toEqual({ allowProperties: 'true', globals: 'process,cache' });
  });

  it('reads a missing option as false and no globals as none', () => {
    const facts = ATOMIC_UPDATES.facts?.('a.ts', [], { root: '/', environment: {} });
    expect(facts).toEqual({ allowProperties: 'false', globals: '' });
  });
});
