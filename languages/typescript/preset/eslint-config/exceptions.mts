import type { Linter } from 'eslint';
import { canonicalRule, isAddedRule } from '../../../../shared/exceptions/rule-names.mts';
import { TYPESCRIPT_SIZE_RULES } from '../../../../shared/project-rules/size-rules.mts';
import {
  MUTATION_EXCEPTION_RULES,
  SHARED_EXCEPTION_RULES,
  TEST_RUN_EXCEPTION_RULES,
  TYPESCRIPT_PROJECT_EXCEPTION_RULES,
} from '../../../../shared/policy.mts';
import { PACKAGE_EXCEPTION_RULES } from '../../../../shared/project-rules/hygiene-rules.mts';
import { STRICT_BOUNDARY_RULE_NAMES } from '../architecture/strict-boundary-rules.mts';

export type ExceptionRule = {
  readonly rule: string;
  readonly paths: readonly string[];
  readonly reason?: string;
  readonly function?: string;
};

export const RULE_EXCEPTION_ENTRY = 'nitpicker/rule-exception';

const boundaryRuleNames = STRICT_BOUNDARY_RULE_NAMES;

const NON_ESLINT_EXCEPTION_RULES = [
  ...SHARED_EXCEPTION_RULES,
  ...TYPESCRIPT_PROJECT_EXCEPTION_RULES,
  ...TYPESCRIPT_SIZE_RULES,
  ...MUTATION_EXCEPTION_RULES,
  ...TEST_RUN_EXCEPTION_RULES,
  ...PACKAGE_EXCEPTION_RULES,
];

function unknownRulesError(rules: readonly string[]): Error {
  return new Error(
    `nitpicker.config.json "exceptions" name unknown rules: ${rules.join(', ')}. Only rules nitpicker runs, or rules the project ESLint config adds when tools.eslint.precedence lists "project", can be lifted: check the spelling.`,
  );
}

export function checkExceptionRules(
  configEntries: readonly Linter.Config[],
  exceptionEntries: readonly Linter.Config[],
): void {
  const unknown = exceptionEntries
    .flatMap((entry) => Object.keys(entry.rules ?? {}))
    .filter((rule) => !isKnownRule(configEntries, rule));
  if (unknown.length > 0) {
    throw unknownRulesError([...new Set(unknown)]);
  }
}

function withoutEmptyFileBlocks(configEntries: readonly Linter.Config[]): Linter.Config[] {
  return configEntries.filter(({ files }) => !Array.isArray(files) || files.length > 0);
}

/** The exceptions that can be for a rule of the lint: the others name rules of other tools. */
export function lintExceptions(allExceptions: readonly ExceptionRule[]): ExceptionRule[] {
  const nonEslintRules = new Set<string>(NON_ESLINT_EXCEPTION_RULES);
  return allExceptions.filter(
    ({ rule }) =>
      !(
        isAddedRule(rule) ||
        nonEslintRules.has(canonicalRule(rule)) ||
        boundaryRuleNames.includes(rule)
      ),
  );
}

export function applyRuleExceptions(
  configEntries: readonly Linter.Config[],
  allExceptions: readonly ExceptionRule[] = [],
  { projectRules }: { readonly projectRules?: true } = {},
): Linter.Config[] {
  const exceptions = lintExceptions(allExceptions);
  const unknown = exceptions.filter(({ rule }) => !isKnownRule(configEntries, rule));
  if (!projectRules && unknown.length > 0) {
    throw unknownRulesError(unknown.map(({ rule }) => rule));
  }
  return withoutEmptyFileBlocks([
    ...configEntries,
    ...exceptions.map(({ rule, paths }) => ({
      name: RULE_EXCEPTION_ENTRY,
      files: [...paths],
      rules: { [rule]: 'off' as const },
    })),
  ]);
}

export function applyMatchingRuleExceptions(
  configEntries: readonly Linter.Config[],
  exceptions: readonly ExceptionRule[] = [],
): Linter.Config[] {
  return applyRuleExceptions(
    configEntries,
    exceptions.filter(({ rule }) => isConfiguredRule(configEntries, rule)),
  );
}

function isConfiguredRule(configEntries: readonly Linter.Config[], rule: string): boolean {
  return configEntries.some((entry) => Object.hasOwn(entry.rules ?? {}, rule));
}

function isKnownRule(configEntries: readonly Linter.Config[], rule: string): boolean {
  const separator = rule.lastIndexOf('/');
  const pluginName = separator === -1 ? undefined : rule.slice(0, separator);
  const localName = separator === -1 ? rule : rule.slice(separator + 1);
  return (
    isConfiguredRule(configEntries, rule) ||
    (pluginName !== undefined &&
      configEntries.some(({ plugins }) => plugins?.[pluginName]?.rules?.[localName] !== undefined))
  );
}
