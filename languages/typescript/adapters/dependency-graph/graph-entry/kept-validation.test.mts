import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { withKeptValidation } from './kept-validation.mts';

let folder: string;

beforeEach(() => {
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-kept-validation-'));
});

afterEach(() => {
  rmSync(folder, { recursive: true, force: true });
});

function checking() {
  const validate = vi.fn((ruleSet: unknown) => ruleSet);
  const kept = (validator = 'one') =>
    withKeptValidation(validate, { validator, environment: { NITPICKER_RUN_SCRATCH: folder } });
  return { validate, kept };
}

const rules = (pattern: unknown) => ({ forbidden: [{ from: { path: pattern }, to: {} }] });

describe('a rule set that a run has found valid', () => {
  it('is not checked again by a later process of the run', () => {
    const { validate, kept } = checking();
    const [first, again] = [rules('^src'), rules('^src')];

    expect([kept()(first), kept()(again)]).toEqual([first, again]);
    expect(validate).toHaveBeenCalledTimes(1);
  });

  it.each([
    ['text', '^src', '^lib'],
    ['regular expressions', /^src/u, /^lib/u],
  ])('is told apart from another by its %s', (_case, first, other) => {
    const { validate, kept } = checking();

    kept()(rules(first));
    kept()(rules(other));

    expect(validate).toHaveBeenCalledTimes(2);
  });

  it('is not checked again for another package that only has another configuration file', () => {
    const { validate, kept } = checking();
    const at = (fileName: string) => ({ options: { tsConfig: { fileName } }, forbidden: [] });

    kept()(at('/one/tsconfig.json'));
    kept()(at('/two/tsconfig.json'));

    expect(validate).toHaveBeenCalledTimes(1);
  });

  it('has only its new forbidden rules checked when the rest is known', () => {
    const { validate, kept } = checking();
    const set = (...names: string[]) => ({
      forbidden: names.map((name) => ({ name })),
      options: {},
    });

    kept()(set('a', 'b'));
    kept()(set('b', 'c'));

    expect(validate.mock.calls).toEqual([[set('a', 'b')], [set('c')]]);
  });

  it('is checked whole when something beside the forbidden rules changed', () => {
    const { validate, kept } = checking();
    const set = (allowed: string) => ({ forbidden: [{ name: 'a' }], allowed: [{ name: allowed }] });

    kept()(set('x'));
    kept()(set('y'));

    expect(validate.mock.calls).toEqual([[set('x')], [set('y')]]);
  });

  it('is checked again by another copy of the tool', () => {
    const { validate, kept } = checking();

    kept('one')(rules('^src'));
    kept('other')(rules('^src'));

    expect(validate).toHaveBeenCalledTimes(2);
  });

  it('is checked every time when it is not valid', () => {
    const validate = vi.fn(() => {
      throw new Error('unsafe');
    });
    const kept = () =>
      withKeptValidation(validate, {
        validator: 'one',
        environment: { NITPICKER_RUN_SCRATCH: folder },
      });

    expect(() => kept()(rules('^src'))).toThrow('unsafe');
    expect(() => kept()(rules('^src'))).toThrow('unsafe');
  });

  it.each([{}, { NITPICKER_RUN_SCRATCH: '/nowhere/at/all' }])(
    'is not kept outside a run folder (%o)',
    (environment) => {
      const validate = vi.fn((ruleSet: unknown) => ruleSet);

      const kept = withKeptValidation(validate, { validator: 'one', environment });
      kept(rules('^src'));
      kept(rules('^src'));

      expect(validate).toHaveBeenCalledTimes(2);
    },
  );
});
