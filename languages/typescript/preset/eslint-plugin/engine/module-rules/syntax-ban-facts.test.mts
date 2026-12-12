import { describe, expect, it } from 'vitest';
import { promiseChainRule } from '../../../eslint-config/strict/strict-control-flow.mts';
import { defaultExportSelectors } from '../../../eslint-config/strict/strict-declarations.mts';
import { nullSelectorsFor } from '../../../eslint-config/strict/strict-escape-hatches.mts';
import { runsOnEngine } from '../engine-requests.mts';
import { knownSelectors, syntaxBanFacts } from './syntax-ban-facts.mts';

const promiseChain = promiseChainRule['nitpicker/no-promise-chain'];
const configured = {
  'nitpicker/no-promise-chain': Array.isArray(promiseChain) ? promiseChain.slice(1) : [],
  'nitpicker/no-default-export': defaultExportSelectors,
  'nitpicker/no-null': nullSelectorsFor(),
  'nitpicker/no-null (React)': nullSelectorsFor({ react: true }),
};

describe('facts of the syntax ban rules', () => {
  it('knows every selector the strict config gives them', () => {
    const checked = Object.entries(configured).map(([rule, options]) => ({
      rule,
      given: options.length > 0,
      known: knownSelectors(options),
    }));

    expect(checked).toEqual(
      Object.keys(configured).map((rule) => ({ rule, given: true, known: true })),
    );
  });

  it('keeps a rule with another selector on its JS original', () => {
    const other = { selector: 'Identifier', message: 'No names.' };

    expect(runsOnEngine(['nitpicker/no-null', ['error', ...configured['nitpicker/no-null']]])).toBe(
      true,
    );
    expect(runsOnEngine(['nitpicker/no-null', ['error', other]])).toBe(false);
    expect(runsOnEngine(['nitpicker/no-promise-chain', 'error'])).toBe(true);
  });

  it('names the form of each selector with its message, the last message of a repeated one', () => {
    const [chain] = configured['nitpicker/no-promise-chain'];
    const selector: unknown = Reflect.get(Object(chain), 'selector');

    expect(
      syntaxBanFacts('src/a.ts', [
        { selector, message: 'First.' },
        { selector: "ExportSpecifier[exported.name='default']", message: 'Named.' },
        { selector, message: 'Last.' },
      ]),
    ).toEqual({
      bans: JSON.stringify([
        ['promise-chain', 'Last.'],
        ['default-export-specifier', 'Named.'],
      ]),
    });
  });

  it('knows no selector of an option that gives none as text', () => {
    expect(knownSelectors([{ message: 'No selector.' }, { selector: 7 }])).toBe(false);
    expect(syntaxBanFacts('src/a.ts', [{ selector: 7, message: 'Bad.' }])).toEqual({
      bans: JSON.stringify([[null, 'Bad.']]),
    });
  });
});
