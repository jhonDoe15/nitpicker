import { configError, TYPESCRIPT_ONLY_KEYS } from '../../../shared/config.mts';
import { canonicalRule } from '../../../shared/exceptions/rule-names.mts';
import { rulesReportedBy } from '../../../shared/exceptions/presets/preset-rules.mts';
import { SHARED_EXCEPTION_RULES } from '../../../shared/policy.mts';
import { JAVA_LINE_LENGTH, JAVA_SIZE_RULES } from '../../../shared/project-rules/size-rules.mts';
import { fieldOf, listOf, textOf } from '../../../shared/values/readers.mts';
import type { JavaConfig } from '../adapters/typed/java-policy-types.mts';
import { JAVA_TOOLS } from './gradle-presets.mts';
import { isJavaFindingRule, validateJavaFindingRule } from './java-finding-rules.mts';

const canonical: (rule: string) => string = canonicalRule;

export const NATIVE_LINE_LENGTH: Readonly<Record<string, string>> = {
  java: `Java line length follows the formatter (google-java-format wraps at ${String(JAVA_LINE_LENGTH)}, palantir-java-format and Spring Java Format at 120); with the "conventions" key "java.formatter" set to "none", "java.lineLength" (any number of columns) sets it, as does max on LineLength in config/checkstyle/checkstyle.xml once "tools": { "checkstyle": { "precedence": ["project"] } } opts in, and an exception for "line-length-limit" lifts the rule for some paths`,
  kotlin: `the "conventions" key "kotlin.lineLength" (any number of columns) sets it for ktlint, ktfmt and detekt when a formatter runs; otherwise set style>MaxLineLength in config/detekt/detekt.yml and opt in with "tools": { "detekt": { "precedence": ["project"] } }; the Java files follow "java.lineLength" (${String(JAVA_LINE_LENGTH)} with google-java-format, 120 with palantir-java-format or Spring Java Format, and with no formatter the measured width or 120, or max on LineLength in config/checkstyle/checkstyle.xml once "tools": { "checkstyle": { "precedence": ["project"] } } opts in), and an exception for "line-length-limit" lifts that for some paths`,
};
export const JAVA_EXCEPTION_RULES = [
  ...rulesReportedBy('java', SHARED_EXCEPTION_RULES),
  ...JAVA_SIZE_RULES,
];

export function validateJavaConfig(config: JavaConfig): void {
  const typescriptOnly = TYPESCRIPT_ONLY_KEYS.filter(
    (key) => !['exceptions', 'tools'].includes(key),
  );
  const unsupported = typescriptOnly.filter((key) => fieldOf(config, key) !== undefined);
  if (unsupported.length > 0) {
    const preset = textOf(config.preset);
    throw configError(
      `"${textOf(unsupported[0])}" is not supported with "preset": "${preset}": it describes the TypeScript source layout and React rules, which the ${preset} preset does not have. Not supported with ${preset}: ${typescriptOnly.join(', ')}. Shared by all presets: thresholds, exclude, legacyInventory`,
    );
  }
  if (config.preset === 'java' && Array.isArray(config.exceptions)) {
    for (const [index, entry] of listOf(config.exceptions).entries()) {
      validateJavaExceptionRule(entry, `exceptions[${String(index)}].rule`);
    }
  }
  if (config.thresholds?.['lineLength'] !== undefined) {
    throw configError(
      `"thresholds.lineLength" is not supported with "preset": "${textOf(config.preset)}": ${textOf(NATIVE_LINE_LENGTH[textOf(config.preset)])}`,
    );
  }
}

function validateJavaExceptionRule(entry: unknown, label: string): void {
  const rule = fieldOf(entry, 'rule');
  if (typeof rule !== 'string' || rule === '' || JAVA_EXCEPTION_RULES.includes(canonical(rule))) {
    return;
  }
  if (!isJavaFindingRule(rule)) {
    throw configError(
      `"${label}" must name a finding as it is printed, "<tool>/<rule>" (for example "pmd/SpringConstructorInjection"), or one of ${JAVA_EXCEPTION_RULES.join(', ')}. Tools: ${JAVA_TOOLS.join(', ')}`,
    );
  }
  validateJavaFindingRule({ rule, paths: fieldOf(entry, 'paths') }, label);
}
