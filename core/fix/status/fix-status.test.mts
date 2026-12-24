import { describe, expect, it } from 'vitest';
import { defineRecipes } from '../test-support/engine-views.mts';
import type { RecipeSpec } from '../test-support/engine-views.mts';
import {
  DEFAULT_FIX_SOURCES,
  EVERY_RECIPE,
  fixStatusFor as typedFixStatusFor,
  withFixStatus,
} from './fix-status.mts';
import { emptyRuleNotes } from './rule-notes.mts';
import { matcherOf, recipeListings } from './status-types.mts';
import type { Fields } from './status-types.mts';
import type { FixStatusSources } from '../typed/fix-types.mts';
import { fixText } from '../../../shared/reference/fix-status.mts';
import { fieldOf, fieldsOf, textOf } from '../../../shared/values/readers.mts';

function ruleEntry({
  tool,
  rule,
  ...fields
}: { readonly tool: string; readonly rule: string } & Fields) {
  return { id: `${tool}/${rule}`, tool, rule, ...fields };
}

function fixOf(fields: Fields): Record<string, string> {
  return Object.fromEntries(
    Object.entries(fieldsOf(fieldOf(fields, 'fix'))).map(([preset, status]) => [
      preset,
      textOf(status),
    ]),
  );
}

function fixStatusFor(candidate: Fields, preset: string, own?: FixStatusSources) {
  return typedFixStatusFor(matcherOf(candidate), preset, own);
}

function entry(tool: string, rule: string, fields: Fields = {}) {
  const analyzers = { java: ['java'], kotlin: ['kotlin'] };
  return ruleEntry({ tool, rule, page: 'java-checkstyle', analyzers, summary: 'x', ...fields });
}

function recipe(id: string, fields: Partial<RecipeSpec> = {}): RecipeSpec {
  return {
    id,
    rules: [{ tool: 'checkstyle', rule: 'Demo' }],
    presets: ['java'],
    scope: 'file',
    safety: 'safe',
    plan: () => ({ fixes: [] }),
    ...fields,
  };
}

function sources(recipes: readonly RecipeSpec[]): FixStatusSources {
  return { recipes: defineRecipes(recipes), formatters: [] };
}

describe('fixStatusFor', () => {
  it('is automatic for a safe recipe in its presets only', () => {
    const own = sources([recipe('safe-demo')]);

    expect(fixStatusFor(entry('checkstyle', 'Demo'), 'java', own)).toBe('automatic');
    expect(fixStatusFor(entry('checkstyle', 'Demo'), 'kotlin', own)).toBe('none');
    expect(fixStatusFor(entry('checkstyle', 'Other'), 'java', own)).toBe('none');
  });

  it('needs --fix --rule for a recipe that wants a review, and a safe recipe wins over it', () => {
    const review = recipe('review-demo', { safety: 'review' });

    expect(fixStatusFor(entry('checkstyle', 'Demo'), 'java', sources([review]))).toBe('review');
    expect(
      fixStatusFor(entry('checkstyle', 'Demo'), 'java', sources([review, recipe('safe-demo')])),
    ).toBe('automatic');
  });

  it('matches a recipe rule against a pattern entry and a finding tool', () => {
    const family = entry('eslint', 'x/*', { pattern: '^x/', findingTools: ['eslint-lint'] });
    const own = sources([recipe('demo', { rules: [{ tool: 'eslint-lint', rule: 'x/one' }] })]);

    expect(fixStatusFor(family, 'java', own)).toBe('automatic');
  });

  it('is automatic for a rule a tool fixer fixes in the preset', () => {
    const fixed = entry('eslint', 'curly', { fixableIn: ['java'] });

    expect(fixStatusFor(fixed, 'java', sources([]))).toBe('automatic');
    expect(fixStatusFor(fixed, 'kotlin', sources([]))).toBe('none');
  });
});

describe('the registered fixers', () => {
  it('gives every recipe rule an automatic or review status in the reference', () => {
    const rule = recipeListings(EVERY_RECIPE).find(({ presets }) => presets.includes('java'))
      ?.rules[0];
    const found = withFixStatus(entry(textOf(rule?.tool), textOf(rule?.rule)), DEFAULT_FIX_SOURCES);

    expect(fieldOf(found, 'fix')).toEqual({ java: 'automatic', kotlin: 'none' });
  });

  it('marks the formatter findings automatic in the presets that run the formatter', () => {
    const format = (tool: string, rule: string) => fieldOf(withFixStatus(entry(tool, rule)), 'fix');

    expect(format('google-java-format', 'format')).toEqual({
      java: 'automatic',
      kotlin: 'automatic',
    });
    expect(format('ktfmt', 'format')).toEqual({ java: 'none', kotlin: 'automatic' });
  });
});

describe('withFixStatus', () => {
  it('drops the tool fixer hint and gives the status per preset the entry has', () => {
    const found = withFixStatus(entry('eslint', 'curly', { fixableIn: ['java'] }), sources([]));

    expect(fieldOf(found, 'fixableIn')).toBeUndefined();
    expect(fieldOf(found, 'fix')).toEqual({ java: 'automatic', kotlin: 'none' });
  });
});

describe('the rustfmt and black rules', () => {
  it('are automatic in their presets', () => {
    expect(fixStatusFor(entry('rustfmt', 'format'), 'rust')).toBe('automatic');
    expect(fixStatusFor(entry('black', 'format'), 'python')).toBe('automatic');
  });
});

describe('rules the language fixers select', () => {
  const found = (tool: string, rule: string, preset: string) =>
    fixStatusFor(entry(tool, rule), preset, DEFAULT_FIX_SOURCES);

  it('counts the ruff fixes the gate promotes as automatic and the reviewed ones as review', () => {
    expect(found('ruff', 'PT018', 'python')).toBe('automatic');
    expect(found('ruff', 'E711', 'python')).toBe('review');
    expect(found('ruff', 'T201', 'python')).toBe('review');
    expect(found('ruff', 'T201', 'java')).toBe('none');
  });
  it('counts ESLint suggestions by their safety', () => {
    expect(found('eslint-lint', 'no-prototype-builtins', 'typescript')).toBe('automatic');
    expect(found('eslint-lint', 'use-isnan', 'javascript')).toBe('review');
    expect(found('eslint-lint', 'no-empty', 'typescript')).toBe('none');
    expect(found('eslint-lint', 'nitpicker/no-falsy-default', 'typescript')).toBe('review');
  });
});

describe('fixText', () => {
  it('says it in a sentence, or per preset when the presets differ', () => {
    const found = withFixStatus(entry('checkstyle', 'Demo'), sources([recipe('d')]));
    const review = { id: 'checkstyle/Demo', fix: { java: 'review' } };

    expect(fixText({ id: 'checkstyle/Demo', fix: fixOf(found) }, ['java', 'kotlin'])).toBe(
      'Automatic in Java, none in Kotlin.',
    );
    expect(fixText(review, ['java'])).toBe(
      'With `nitpicker --fix --rule checkstyle/Demo`: `--fix` alone skips the rewrite, because it needs a review.',
    );
  });
});

describe('emptyRuleNotes', () => {
  const notes = (result: { notes?: string[]; fixedFiles?: string[] }, selectedRules = ['x/y']) =>
    emptyRuleNotes({ selectedRules, recipes: undefined, result });

  it('adds nothing once the run printed something, or with no selected rule', () => {
    expect([
      notes({ notes: ['n'] }),
      notes({ fixedFiles: ['a.ts'] }),
      notes({}, []),
      notes({}),
    ]).toEqual([
      [],
      [],
      [],
      ['--fix --rule x/y: nitpicker has no fixer named x/y in the typescript preset'],
    ]);
  });
});
