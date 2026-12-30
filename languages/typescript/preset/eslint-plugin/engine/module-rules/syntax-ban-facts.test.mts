import { describe, expect, it } from 'vitest';
import {
  ruleOptions,
  strictSyntaxPolicy,
} from '../../../eslint-config/test-support/strict-scopes.mts';
import { policyPart } from '../../../test-support/policy-part.mts';
import { runsOnEngine } from '../engine-requests.mts';
import { knownSelectors, syntaxBanFacts } from './syntax-ban-facts.mts';

const strictSyntaxConfig = await strictSyntaxPolicy();
const reactSyntaxConfig = await policyPart(['syntax'], {
  manifest: { dependencies: { react: '19.0.0' } },
});

function given(rule: string, config = strictSyntaxConfig): unknown[] {
  return ruleOptions(config, rule).flat();
}

const configured = {
  'nitpicker/no-promise-chain': given('nitpicker/no-promise-chain'),
  'nitpicker/no-default-export': given('nitpicker/no-default-export'),
  'nitpicker/no-null': given('nitpicker/no-null'),
  'nitpicker/no-null (React)': given('nitpicker/no-null', reactSyntaxConfig),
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
      syntaxBanFacts([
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
    expect(syntaxBanFacts([{ selector: 7, message: 'Bad.' }])).toEqual({
      bans: JSON.stringify([[null, 'Bad.']]),
    });
  });
});
