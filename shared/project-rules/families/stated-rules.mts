import type { RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const STATED_RULE_IDS = {
  repeatedFormat: 'repeated-format',
  restatedList: 'restated-list',
};

export function statedRules(ids: RuleKeys<typeof STATED_RULE_IDS>): RuleEntry[] {
  return [
    {
      id: ids.repeatedFormat,
      check: 'structure',
      limit:
        'report-only: one regex with the same pattern and flags written in two or more production files of one package (the nearest folder with a `package.json`, `pom.xml`, Gradle build file or `Cargo.toml`): a regex literal or `new RegExp` of strings, Java `Pattern.compile` and Rust `Regex::new` of a string; a pattern under 12 characters, with fewer than 4 characters of its own, or that is one plain word with anchors states no format and is left out',
      enforcedBy: {
        typescript: true,
        javascript: true,
        java: true,
        kotlin: false,
        python: false,
        go: false,
        rust: true,
      },
      reportOnly: true,
    },
    {
      id: ids.restatedList,
      check: 'structure',
      limit:
        'report-only: a TypeScript union of 3 or more strings that equals a constant array, `Set` or string enum, or a Java `List.of`, `Set.of`, `Arrays.asList` or array of 3 or more strings that equals the constants of an enum, when both are in one file or one file imports the other (Java: or both are in one folder)',
      enforcedBy: {
        typescript: true,
        javascript: false,
        java: true,
        kotlin: false,
        python: false,
        go: false,
        rust: false,
      },
      reportOnly: true,
    },
  ];
}
