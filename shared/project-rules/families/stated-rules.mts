import type { RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const STATED_RULE_IDS = {
  repeatedFormat: 'repeated-format',
  restatedList: 'restated-list',
  secondLibrary: 'second-library',
  helperCopy: 'helper-copy',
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
    {
      id: ids.secondLibrary,
      check: 'structure',
      limit:
        'report-only: a production file that imports a second library for a job (dates, HTTP requests, data validation, application state, logging, JSON, command line arguments) that another library of the same package already does in more files; a tie, type-only imports, files that import both, adapters, build scripts and configuration files, and a date library a picker of the package requires are left alone',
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
      id: ids.helperCopy,
      check: 'structure',
      limit:
        'report-only: a small function with the same body, parameter types and free names as one in another file, under a different name or in another package, when it can call that one: in its own or an enclosing folder, in a package it depends on, or in a folder its own folder already imports from; tests, framework-wired and platform-specific functions, bodies with fewer than two operations and type guards for named types are left alone',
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
  ];
}
