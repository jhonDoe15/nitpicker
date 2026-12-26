import type { PageDescription } from './typed/entry-types.mts';

export const PAGES: readonly PageDescription[] = [
  {
    id: 'checks',
    title: 'Nitpicker checks',
    summary:
      'The checks nitpicker runs itself in every preset: function and file size, CRAP, coverage, mutation, duplicates, coupling, dead code, test runtime, repository hygiene and the policy checks on nitpicker.config.json.',
    guide: 'spec/checks.md',
  },
  {
    id: 'typescript-nitpicker',
    title: 'TypeScript and JavaScript: nitpicker ESLint rules',
    summary:
      "The ESLint rules nitpicker's own plugin adds to the TypeScript and JavaScript presets (`nitpicker/*`).",
    guide: 'docs/typescript-strict-preset.md',
  },
  {
    id: 'typescript-eslint',
    title: 'TypeScript and JavaScript: ESLint core and typescript-eslint rules',
    summary:
      'The rules of ESLint itself and of typescript-eslint that the TypeScript and JavaScript presets turn on, including the restricted syntax, properties and globals.',
    guide: 'docs/typescript-strict-preset.md',
  },
  {
    id: 'typescript-plugins',
    title: 'TypeScript and JavaScript: ESLint plugin rules',
    summary:
      'The rules of the third-party ESLint plugins the presets use: Vitest, React, accessibility, Testing Library, i18n, regular expressions and functional style.',
    guide: 'docs/typescript-strict-preset.md',
  },
  {
    id: 'typescript-static',
    title: 'TypeScript and JavaScript: static checks',
    summary:
      'Prettier, the TypeScript compiler, the dependency-cruiser architecture rules, the entry-point check and the coding-standards checks.',
    guide: 'docs/typescript-strict-preset.md',
  },
  {
    id: 'java-pmd',
    title: 'Java and Kotlin: PMD rules',
    summary:
      "PMD's bestpractices, design, errorprone, multithreading, performance and security categories, as far as nitpicker's rulesets keep them, for Java sources in the Java and Kotlin presets.",
    guide: 'docs/java-preset.md',
  },
  {
    id: 'java-pmd-nitpicker',
    title: 'Java and Kotlin: PMD rules nitpicker adds',
    summary:
      'The rules nitpicker writes for PMD and runs next to its own: the review rules for main and test sources and the Spring and JPA rules, for Java sources in the Java and Kotlin presets.',
    guide: 'docs/java-preset.md',
  },
  {
    id: 'java-checkstyle',
    title: 'Java and Kotlin: Checkstyle rules',
    summary:
      "The checks of Checkstyle's Google style that the Java and Kotlin presets run on Java sources: Java with Gradle or Maven, Kotlin with Gradle.",
    guide: 'docs/java-preset/slice-3-checkstyle.md',
  },
  {
    id: 'java-spotbugs',
    title: 'Java and Kotlin: SpotBugs rules A to L',
    summary:
      'The SpotBugs bug patterns from A to L that the Java and Kotlin presets run on compiled classes: Java with Gradle or Maven, Kotlin with Gradle.',
    guide: 'docs/java-preset.md',
  },
  {
    id: 'java-spotbugs-m-z',
    title: 'Java and Kotlin: SpotBugs rules M to Z',
    summary:
      'The SpotBugs bug patterns from M to Z that the Java and Kotlin presets run on compiled classes: Java with Gradle or Maven, Kotlin with Gradle.',
    guide: 'docs/java-preset.md',
  },
  {
    id: 'java-errorprone',
    title: 'Java and Kotlin: Error Prone checks A to L',
    summary:
      'The Error Prone checks from A to L that the Java and Kotlin presets compile Java sources with: Java with Gradle or Maven, Kotlin with Gradle.',
    guide: 'docs/java-preset/error-prone-and-nullaway.md',
  },
  {
    id: 'java-errorprone-m-z',
    title: 'Java and Kotlin: Error Prone checks M to Z and NullAway',
    summary:
      'The Error Prone checks from M to Z and NullAway that the Java and Kotlin presets compile Java sources with: Java with Gradle or Maven, Kotlin with Gradle.',
    guide: 'docs/java-preset/error-prone-and-nullaway.md',
  },
  {
    id: 'java-nitpicker',
    title: 'Java and Kotlin: nitpicker rules',
    summary:
      'The rules nitpicker adds on top of the JVM tools: ArchUnit architecture rules, Spring configuration findings, the formatter check and the suppression scan, in Java and Kotlin projects.',
    guide: 'docs/java-preset.md',
  },
  {
    id: 'kotlin-detekt',
    title: 'Kotlin: detekt rules',
    summary:
      "detekt's default rules and the one-way rules nitpicker pins on top of them (`detekt.<ruleset>.<Rule>`).",
    guide: 'docs/kotlin-preset/one-way-rules.md',
  },
  {
    id: 'kotlin-nitpicker',
    title: 'Kotlin: nitpicker source checks',
    summary:
      'The Kotlin source checks, the compiler warnings and the ktlint and ktfmt format checks of the Kotlin preset.',
    guide: 'docs/kotlin-preset/source-checks.md',
  },
  {
    id: 'python-ruff',
    title: 'Python: ruff rules',
    summary: "The ruff rules in nitpicker's own ruff config, by rule code.",
    guide: 'docs/python-preset.md',
  },
  {
    id: 'go-vet',
    title: 'Go: go vet',
    summary:
      'The analyzers of `go vet` and the extra `golang.org/x/tools` passes of the Go preset (`vet/*`).',
    guide: 'docs/go-preset.md',
  },
  {
    id: 'go-staticcheck',
    title: 'Go: staticcheck',
    summary: 'The staticcheck checks of the Go preset (`staticcheck/*`).',
    guide: 'docs/go-preset.md',
  },
  {
    id: 'go-linters',
    title: 'Go: other linters',
    summary:
      'The rules of errcheck, modernize, gosec, revive, go-critic, the catalog linters and deadcode in the Go preset.',
    guide: 'docs/go-preset.md',
  },
  {
    id: 'go-nitpicker',
    title: 'Go: nitpicker rules',
    summary:
      "nitpicker's own Go rules (`go-rules/*`), the format checks, compile errors and data races.",
    guide: 'docs/go-preset.md',
  },
  {
    id: 'rust-nitpicker',
    title: 'Rust: nitpicker rules',
    summary:
      "The Rust rules nitpicker's own engine checks (`rust-rules/*`): forms of the shared design rules and rules from bugs fixed in the engine.",
    guide: 'docs/rust-preset.md',
  },
  {
    id: 'python-nitpicker',
    title: 'Python: nitpicker rules',
    summary:
      "The Python rules nitpicker's own script checks (`python-rules/*`), the coupling and import-cycle findings, the ruff format check and the finding for a run in which no tests ran.",
    guide: 'docs/python-preset.md',
  },
  {
    id: 'python-types',
    title: 'Python: type checkers and import contracts',
    summary:
      'mypy, pyright and basedpyright diagnostics, import-linter contracts, the dependency checks and mutmut.',
    guide: 'docs/python-preset.md',
  },
];

export const PAGE_IDS: string[] = PAGES.map(({ id }) => id);
