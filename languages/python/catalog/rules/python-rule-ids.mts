import { RUFF_CONFIG } from '../ruff-config-file.mts';
import { readFileSync } from 'node:fs';
import { escapeRegExp } from '../../../../shared/paths/glob.mts';
import { distance } from '../../../../shared/reference/store.mts';
import { PYTHON_RULE_IDS } from './ids/python-rule-list.mts';

export const RUFF_SELECTOR = /^[A-Z]+\d*$/;
const PYRIGHT_RULE = /^report[A-Z]\w*$/;
const MYPY_CODE = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const NEAR_MISS_DISTANCE = 2;
const REPLACED_RULES: Readonly<Record<string, string>> = {
  S110: 'swallowed-exception',
  S112: 'swallowed-exception',
  FBT001: 'boolean-flag-parameter',
  FBT002: 'boolean-flag-parameter',
};
const RULE_LETTERS = /^[A-Z]+/;
const SHARED_REPLACEMENTS: Readonly<Record<string, string>> = {
  'restating-docstring': 'doc-comment-content',
  'long-docstring': 'doc-comment-content',
};
const RUFF_CODE = /"([A-Z]+\d*)"/g;
const RUFF_CONFIG_TEXT = readFileSync(RUFF_CONFIG, 'utf8');
export const RUFF_SELECT = codesOf('select');
export const RUFF_IGNORE = codesOf('ignore');
export const RUFF_PROMOTED_FIXES = codesOf('extend-safe-fixes');

function codesOf(key: string): string[] {
  const list = new RegExp(`^${escapeRegExp(key)}\\s*=\\s*\\[([^\\]]*)\\]`, 'm').exec(
    RUFF_CONFIG_TEXT,
  );
  return list === null
    ? []
    : [...(list[1] ?? '').matchAll(RUFF_CODE)].map((match) => match[1] ?? '');
}

function selects(code: string, rule: string): boolean {
  return (
    code.startsWith(rule) ||
    (rule.startsWith(code) && RULE_LETTERS.exec(code)?.[0] === RULE_LETTERS.exec(rule)?.[0])
  );
}

function isRuffRule(rule: string): boolean {
  return (
    RUFF_SELECTOR.test(rule) &&
    !RUFF_IGNORE.includes(rule) &&
    RUFF_SELECT.some((code) => selects(code, rule))
  );
}

function isKnownRule(rule: string, projectRuff: boolean): boolean {
  const ruffRule = projectRuff ? RUFF_SELECTOR.test(rule) : isRuffRule(rule);
  return PYTHON_RULE_IDS.includes(rule) || PYRIGHT_RULE.test(rule) || ruffRule;
}

export function ruleIdProblem(
  rule: string,
  { projectRuff }: { projectRuff: boolean } = { projectRuff: false },
): string | undefined {
  if (isKnownRule(rule, projectRuff)) {
    return undefined;
  }
  if (Object.hasOwn(SHARED_REPLACEMENTS, rule)) {
    return `${rule} is now the shared "${String(SHARED_REPLACEMENTS[rule])}" rule: move the entry to the top-level "exceptions" as "${String(SHARED_REPLACEMENTS[rule])}"`;
  }
  if (Object.hasOwn(REPLACED_RULES, rule)) {
    return `ruff ${rule} was replaced by "${String(REPLACED_RULES[rule])}": rename the entry to "${String(REPLACED_RULES[rule])}"`;
  }
  const misspelled = PYTHON_RULE_IDS.find((id) => distance(id, rule) <= NEAR_MISS_DISTANCE);
  if (misspelled !== undefined) {
    return `did you mean "${misspelled}"?`;
  }
  return MYPY_CODE.test(rule)
    ? undefined
    : 'use the id printed in the finding: a ruff code or prefix the preset selects, a python-rules id, a mypy error code or a pyright or basedpyright report rule';
}
