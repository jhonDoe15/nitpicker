import { describe, expect, it } from 'vitest';
import {
  canonicalRule,
  exceptionRoute,
  isAddedRule,
  normalizeFunctionName,
  toolPrefixError,
} from './rule-names.mts';
import { STATED_RULE_IDS } from '../project-rules/families/stated-rules.mts';

describe('canonicalRule', () => {
  it.each([
    ['function-lines-limit', 'function-lines-limit'],
    ['structure/function-lines-limit', 'function-lines-limit'],
    ['jacoco/changed-branch-coverage', 'changed-branch-coverage'],
    ['dead-code/exports', 'exports'],
    ['facts/doc-comment-content', 'doc-comment-content'],
    ['structure/result-slip', 'result-slip'],
    ['facts/result-slip', 'result-slip'],
    ['facts/integer-slip', 'integer-slip'],
    ['facts/shorter-condition', 'shorter-condition'],
    ['facts/decided-condition', 'decided-condition'],
    ['facts/duplicate-branch', 'duplicate-branch'],
    ['coding-standards/runtime-boundary/domain', 'runtime-boundary/domain'],
    ['pmd/UnusedPrivateField', 'pmd/UnusedPrivateField'],
    ['pmd/function-lines-limit', 'pmd/function-lines-limit'],
    ['react-hooks/exhaustive-deps', 'react-hooks/exhaustive-deps'],
    ['rust-rules/failed-read-as-empty', 'rust-rules/failed-read-as-empty'],
    ['T201', 'T201'],
  ])('%s names %s', (rule, expected) => {
    expect(canonicalRule(rule)).toBe(expected);
  });
});

describe('isAddedRule', () => {
  it.each([
    ['crap-score-limit', true],
    ['crap/crap-score-limit', true],
    ['runtime-boundary/domain', true],
    ['no-production-to-test', true],
    ['pmd/UnusedPrivateField', false],
    ['TS2322', false],
  ])('%s is %s', (rule, expected) => {
    expect(isAddedRule(rule)).toBe(expected);
  });
});

describe('the rules over stated values', () => {
  it.each(Object.values(STATED_RULE_IDS))('%s takes exceptions with its tool prefix', (rule) => {
    expect(isAddedRule(rule)).toBe(true);
    expect(canonicalRule(`structure/${rule}`)).toBe(rule);
  });
});

describe('toolPrefixError', () => {
  it.each([
    ['structure/function-lines-limit', 'java', undefined],
    ['jacoco/changed-branch-coverage', 'java', undefined],
    ['coverage-py/changed-branch-coverage', 'python', undefined],
    ['changed-branch-coverage', 'python', undefined],
    ['pmd/UnusedPrivateField', 'java', undefined],
    ['facts/doc-comment-content', 'java', undefined],
    ['facts/doc-comment-content', 'kotlin', undefined],
    ['facts/doc-comment-content', 'python', undefined],
    ['facts/result-slip', 'python', undefined],
    ['facts/shorter-condition', 'python', undefined],
    ['facts/integer-slip', 'go', undefined],
    ['facts/decided-condition', 'go', undefined],
    ['facts/duplicate-branch', 'go', undefined],
    ['structure/result-slip', 'java', undefined],
    ['rust-rules/failed-read-as-empty', 'rust', undefined],
    ['structure/failed-read-as-empty', 'typescript', undefined],
    ['structure/integer-slip', 'kotlin', undefined],
    [
      'facts/doc-comment-content',
      'typescript',
      'unknown tool prefix "facts" for doc-comment-content: use the rule bare',
    ],
    [
      'bogus/function-parameters-limit',
      'typescript',
      'unknown tool prefix "bogus" for function-parameters-limit: use the rule bare or as structure/function-parameters-limit',
    ],
    [
      'jacoco/changed-branch-coverage',
      'python',
      'unknown tool prefix "jacoco" for changed-branch-coverage: use the rule bare or as coverage-py/changed-branch-coverage',
    ],
    [
      'pmd/function-lines-limit',
      'java',
      'unknown tool prefix "pmd" for function-lines-limit: use the rule bare or as structure/function-lines-limit',
    ],
    [
      'pmd/function-lines-limit',
      undefined,
      'unknown tool prefix "pmd" for function-lines-limit: use the rule bare or as structure/function-lines-limit',
    ],
    [
      'pmd/function-lines-limit',
      'cobol',
      'unknown tool prefix "pmd" for function-lines-limit: use the rule bare or as structure/function-lines-limit',
    ],
    ['structure/function-lines-limit', undefined, undefined],
  ])('%s in %s', (rule, preset, expected) => {
    expect(toolPrefixError(rule, preset)).toBe(expected);
  });
});

describe('normalizeFunctionName', () => {
  it.each([
    ['Calc::classify( int a , int b)', 'Calc.classify'],
    ['Store.save', 'Store.save'],
    ['Tests.`handles (x) input`', 'Tests.`handles (x) input`'],
    ['Tests.`handles (x) input`(a)', 'Tests.`handles (x) input`'],
    ['(anonymous)', '(anonymous)'],
  ])('%s is %s', (name, expected) => {
    expect(normalizeFunctionName(name)).toBe(expected);
  });
});

describe('exceptionRoute', () => {
  it('prints the entry with an obvious placeholder reason', () => {
    expect(
      exceptionRoute({ rule: 'crap-score-limit', path: 'src/a.ts', function: 'Store.save' }),
    ).toBe(
      'If this is intended, add {"rule":"crap-score-limit","paths":["src/a.ts"],"function":"Store.save","reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('escapes the glob characters of the path', () => {
    expect(exceptionRoute({ rule: 'duplicate-clone', path: 'src/{x}/[id]/a,b*?.ts' })).toBe(
      'If this is intended, add {"rule":"duplicate-clone","paths":["src/\\\\{x\\\\}/\\\\[id\\\\]/a\\\\,b\\\\*\\\\?.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('names the python.exceptions list for a rule the top-level list does not take', () => {
    expect(exceptionRoute({ rule: 'T201', path: 'src/a.py', key: 'python.exceptions' })).toBe(
      'If this is intended, add {"rule":"T201","paths":["src/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
    );
  });

  it('has no route for a finding that has no path', () => {
    expect(exceptionRoute({ rule: 'T201', path: undefined })).toBeUndefined();
  });

  it('names a declaration', () => {
    expect(
      exceptionRoute({
        rule: 'exports',
        path: 'src/lib.ts',
        name: 'unusedA',
      }),
    ).toBe(
      'If this is intended, add {"rule":"exports","paths":["src/lib.ts"],"name":"unusedA","reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });
});
