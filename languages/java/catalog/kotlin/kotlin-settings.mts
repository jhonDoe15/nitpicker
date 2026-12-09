import { fieldOf, fieldsOf, listOf, textOf } from '../../../../shared/values/readers.mts';

const EXCEPTIONS = 'exceptions';
const PRESET = 'preset';
const KOTLIN_PRESET = 'kotlin';
const KOTLIN_RULE_ALIASES = new Map<string, string>([
  ['kotlin-source/IoCallInLoop', 'effects/IoCallInLoop'],
]);
export const KOTLIN_DEPRECATED_RULES: string[] = [...KOTLIN_RULE_ALIASES.keys()];
export const KOTLIN_FORMATTERS: string[] = ['ktlint', 'ktfmt', 'none'];
export const KOTLIN_KEYS: string[] = ['formatter', 'detektConfig'];

function aliasOf(entry: unknown): string | undefined {
  const rule = fieldOf(entry, 'rule');
  return typeof rule === 'string' ? KOTLIN_RULE_ALIASES.get(rule) : undefined;
}

function aliasedEntries(config: unknown): unknown[] {
  return fieldOf(config, PRESET) === KOTLIN_PRESET && Array.isArray(fieldOf(config, EXCEPTIONS))
    ? listOf(fieldOf(config, EXCEPTIONS)).filter((entry) => aliasOf(entry) !== undefined)
    : [];
}

export function withKotlinRuleAliases(config: Record<string, unknown>): Record<string, unknown>;
export function withKotlinRuleAliases(config: unknown): unknown;
export function withKotlinRuleAliases(config: unknown): unknown {
  if (aliasedEntries(config).length === 0) {
    return config;
  }
  return {
    ...fieldsOf(config),
    exceptions: listOf(fieldOf(config, EXCEPTIONS)).map((entry) => {
      const alias = aliasOf(entry);
      return alias === undefined ? entry : { ...fieldsOf(entry), rule: alias };
    }),
  };
}

export function kotlinRuleAliasNotices(config: unknown): string[] {
  const renamed = [
    ...new Set(aliasedEntries(config).map((entry) => textOf(fieldOf(entry, 'rule')))),
  ];
  return renamed.map(
    (rule) =>
      `The exception rule "${rule}" is now "${textOf(KOTLIN_RULE_ALIASES.get(rule))}": nitpicker reads the old name for now; rename it in nitpicker.config.json.`,
  );
}
