import type { LanguageColumns, RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const FAMILY_RULE_IDS = {
  parallelModules: 'parallel-modules',
  repeatedKeyTable: 'repeated-key-table',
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
  repeatedKeyTable:
    'report-only: a top-level constant object literal, or an object literal directly inside one, whose 3 or more name keys (letters, digits, `_`, `$` and `-`, not starting with a digit) all hold values of one kind (strings, numbers, booleans, objects, arrays, functions or names) and are all but 1 or 2 of a key set that the tables of 4 or more other modules spell out in full; tables with a spread or a computed key do not count, and tables typed or checked as a mapped type or as `Record<K, ...>` with `K` narrower than `string`, `number` and `symbol` and not inside `Partial` (where the compiler finds a missing key) are not reported',
};

export function familyRules(ids: RuleKeys<typeof FAMILY_RULE_IDS>): RuleEntry[] {
  return Object.entries(LIMITS).map(([key, limit]) => ({
    id: String(Reflect.get(ids, key)),
    check: 'structure',
    limit,
    reportOnly: true as const,
  }));
}
