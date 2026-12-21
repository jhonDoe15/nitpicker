import type { LanguageColumns, RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const FAMILY_RULE_IDS = {
  parallelModules: 'parallel-modules',
};

const FAMILY_RULES: string[] = Object.values(FAMILY_RULE_IDS);

const FAMILY_LISTS = ['modules', 'definitions'];

export const FAMILY_RULE_LISTS: Readonly<Record<string, readonly string[]>> = Object.fromEntries(
  FAMILY_RULES.map((rule) => [rule, FAMILY_LISTS]),
);

const TYPESCRIPT_ONLY: LanguageColumns = {
  typescript: true,
  javascript: true,
  java: false,
  python: false,
  kotlin: false,
  go: false,
  rust: false,
};

export const FAMILY_RULE_LANGUAGES: Readonly<Record<string, LanguageColumns>> = Object.fromEntries(
  FAMILY_RULES.map((rule) => [rule, TYPESCRIPT_ONLY]),
);

const LIMITS: RuleKeys<typeof FAMILY_RULE_IDS> = {
  parallelModules:
    'report-only: 3 or more production modules in different folders that share 4 or more top-level parts, 2 of them functions or classes: types, interfaces, enums and constants with the same tokens, and functions or classes of 20 tokens or more and one name with at least 65% of the same tokens in any order; names match once a word of the module path (`go` in `go/go-analyzer.ts`) is left out, entry points (default exports, HTTP method handlers) and framework route settings (`dynamic`, `revalidate`, `runtime`, `metadata`...) do not count, and a name that more than 64 modules define is skipped',
};

export function familyRules(ids: RuleKeys<typeof FAMILY_RULE_IDS>): RuleEntry[] {
  return Object.entries(LIMITS).map(([key, limit]) => ({
    id: String(Reflect.get(ids, key)),
    check: 'structure',
    limit,
    reportOnly: true as const,
  }));
}
