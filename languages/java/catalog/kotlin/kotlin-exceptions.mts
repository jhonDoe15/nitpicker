import { configError, validateProjectRelativePath } from '../../../../shared/config.mts';
import { canonicalRule } from '../../../../shared/exceptions/rule-names.mts';
import { suggestionOrAllowed } from '../../../../shared/messages/closest-match.mts';
import { fieldOf, isPlainObject, listOf } from '../../../../shared/values/readers.mts';
import { JAVA_TOOLS } from '../gradle-presets.mts';
import { isJavaFindingRule, validateJavaFindingRule } from '../java-finding-rules.mts';
import { KOTLIN_FORMATTERS, KOTLIN_KEYS } from './kotlin-settings.mts';
import EXCEPTION_RULES from './kotlin-exception-rules.json' with { type: 'json' };

const canonical: (rule: string) => string = canonicalRule;

const EXCEPTIONS = 'exceptions';
const PRESET = 'preset';
const KOTLIN_PRESET = 'kotlin';
const KOTLIN_EXCEPTION_RULES: readonly string[] = EXCEPTION_RULES;
export const DETEKT_RULE = /^detekt\.[a-z-]+\.[A-Z][A-Za-z0-9]*$/;

function isKotlinExceptionRule(printed: string): boolean {
  const rule = canonical(printed);
  return DETEKT_RULE.test(rule) || KOTLIN_EXCEPTION_RULES.includes(rule);
}

function javaRuleOf(entry: unknown): string | undefined {
  const rule = isPlainObject(entry) ? entry['rule'] : undefined;
  return typeof rule !== 'string' || rule === '' || isKotlinExceptionRule(rule) ? undefined : rule;
}

function validateKotlinExceptions(config: unknown): void {
  const exceptions = fieldOf(config, EXCEPTIONS);
  if (fieldOf(config, PRESET) !== KOTLIN_PRESET || !Array.isArray(exceptions)) {
    return;
  }
  for (const [index, entry] of listOf(exceptions).entries()) {
    const rule = javaRuleOf(entry);
    if (rule === undefined) {
      continue;
    }
    if (!isJavaFindingRule(rule)) {
      throw configError(
        `"exceptions[${String(index)}].rule" is "${rule}", which is not a rule with exceptions. Write the rule as the finding prints it; rules with exceptions for the kotlin preset: detekt.<ruleset>.<Rule>, ${KOTLIN_EXCEPTION_RULES.join(', ')}, and, for the Java sources of the project, a finding as it is printed, "<tool>/<rule>" (for example "pmd/UnusedPrivateField"; tools: ${JAVA_TOOLS.join(', ')})`,
      );
    }
    validateJavaFindingRule(
      { rule, paths: fieldOf(entry, 'paths') },
      `exceptions[${String(index)}].rule`,
    );
  }
}

/**
 * Checks the kotlin preset's exception rules and "kotlin" settings. The rule list is a snapshot
 * of the Kotlin rules with exceptions, so that config checks load none of the Kotlin rule code.
 */
export function validateKotlinOptions(config: unknown): void {
  validateKotlinExceptions(config);
  const kotlin = fieldOf(config, 'kotlin');
  if (kotlin === undefined) {
    return;
  }
  if (fieldOf(config, PRESET) !== KOTLIN_PRESET) {
    throw configError('"kotlin" is only supported with "preset": "kotlin"');
  }
  if (!isPlainObject(kotlin)) {
    throw configError('"kotlin" must be an object');
  }
  validateKotlinFields(kotlin);
}

function validateKotlinFields(kotlin: Readonly<Record<string, unknown>>): void {
  for (const key of Object.keys(kotlin)) {
    if (!KOTLIN_KEYS.includes(key)) {
      throw configError(`unknown key "kotlin.${key}"${suggestionOrAllowed(key, KOTLIN_KEYS)}`);
    }
  }
  const { formatter, detektConfig } = kotlin;
  if (
    formatter !== undefined &&
    !(typeof formatter === 'string' && KOTLIN_FORMATTERS.includes(formatter))
  ) {
    throw configError(`"kotlin.formatter" must be one of: ${KOTLIN_FORMATTERS.join(', ')}`);
  }
  if (detektConfig !== undefined) {
    validateProjectRelativePath(detektConfig, 'kotlin.detektConfig');
  }
}
