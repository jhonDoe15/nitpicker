import { DESCRIPTORS } from '../../../languages/descriptors.mts';

const GO_LINT_TOOLS = DESCRIPTORS.go.settings.lintTools;

type Exemption = { readonly presets: readonly string[]; readonly reason: string };

const KOTLIN = 'kotlin';
const PYTHON = 'python';
const TYPESCRIPT = 'typescript';
const JAVASCRIPT = 'javascript';
const RUST = 'rust';

const OWN_ANALYZER =
  "nitpicker's own analyzer: it has no tool config file of the project to read, so there is nothing to layer";

const GO_PINNED_LINTER =
  'runs from the linter program nitpicker pins with its own checks enabled; the project\'s golangci-lint selection would switch checks off, so only the formatter options and the staticcheck checks are read (see "gofumpt", "goimports" and "staticcheck")';

const PRECEDENCE_EXEMPT_TOOLS = new Map<string, Exemption>([
  [
    'oxlint',
    {
      presets: [TYPESCRIPT, JAVASCRIPT],
      reason:
        'the lint engine, chosen with "tools.eslint.engine"; "tools.eslint.precedence" layers the project\'s ESLint config on both engines',
    },
  ],
  [
    'vitest',
    {
      presets: [TYPESCRIPT, JAVASCRIPT],
      reason:
        'a test runner, covered by "tools.tests.precedence" (retries) and "tools.tests.runner"',
    },
  ],
  [
    'basedpyright',
    {
      presets: [PYTHON],
      reason:
        'a variant of the type checker covered by "tools.pyright.precedence", which reads its tables too',
    },
  ],
  [
    'coverage-py',
    {
      presets: [PYTHON],
      reason: 'covered by "tools.coverage.precedence"',
    },
  ],
  [
    'import-linter',
    {
      presets: [PYTHON],
      reason:
        "its contracts are the project's own and nitpicker has none to merge them with; they run as written",
    },
  ],
  [
    'archunit',
    {
      presets: ['java', KOTLIN],
      reason:
        "its rules are the project's own test classes, run as written, and nitpicker has none to merge them with",
    },
  ],
  [
    'jacoco',
    {
      presets: ['java', KOTLIN],
      reason:
        "nitpicker's init script applies its own JaCoCo agent and report; the coverage numbers feed the changed-line checks, so a project's report settings cannot be layered without moving them",
    },
  ],
  [
    'google-java-format',
    {
      presets: ['java', KOTLIN],
      reason:
        'the formatter is followed from the build file as a layout convention (see "conventions" with "java.formatter"), not as a config file',
    },
  ],
  [
    'palantir-java-format',
    {
      presets: ['java', KOTLIN],
      reason:
        'the formatter is followed from the build file as a layout convention (see "conventions" with "java.formatter"), not as a config file',
    },
  ],
  [
    'javac',
    {
      presets: ['java', KOTLIN],
      reason:
        'compiles with the compiler flags nitpicker sets; the build file decides the language level only',
    },
  ],
  [
    'kotlinc',
    {
      presets: [KOTLIN],
      reason:
        'compiles with the compiler flags nitpicker sets; the build file decides the language level only',
    },
  ],
  [
    'forbiddenapis',
    {
      presets: ['java', KOTLIN],
      reason: "nitpicker's own signature lists; there is no project config of the same kind",
    },
  ],
  ['spring', { presets: ['java', KOTLIN], reason: OWN_ANALYZER }],
  ['dependencies', { presets: ['java', KOTLIN, PYTHON], reason: OWN_ANALYZER }],
  ['kotlin-source', { presets: [KOTLIN], reason: OWN_ANALYZER }],
  ['effects', { presets: ['java', KOTLIN], reason: OWN_ANALYZER }],
  ['crap', { presets: ['java', KOTLIN, PYTHON, TYPESCRIPT, JAVASCRIPT], reason: OWN_ANALYZER }],
  [
    'structure',
    {
      presets: ['java', KOTLIN, PYTHON, TYPESCRIPT, JAVASCRIPT, 'go', RUST],
      reason: OWN_ANALYZER,
    },
  ],
  ['coupling', { presets: ['java', KOTLIN, PYTHON, TYPESCRIPT, JAVASCRIPT], reason: OWN_ANALYZER }],
  ['facts', { presets: ['java', KOTLIN, PYTHON, 'go'], reason: OWN_ANALYZER }],
  [
    'test-runtime',
    {
      presets: ['java', KOTLIN, PYTHON, TYPESCRIPT, JAVASCRIPT, 'go'],
      reason: OWN_ANALYZER,
    },
  ],
  [
    'repository-hygiene',
    {
      presets: ['java', KOTLIN, PYTHON, TYPESCRIPT, JAVASCRIPT, 'go', RUST],
      reason: OWN_ANALYZER,
    },
  ],
  [
    'change-history',
    {
      presets: ['java', KOTLIN, PYTHON, TYPESCRIPT, JAVASCRIPT, 'go', RUST],
      reason: OWN_ANALYZER,
    },
  ],
  [
    'mutation',
    {
      presets: [TYPESCRIPT, JAVASCRIPT, 'go'],
      reason:
        'covered by "tools.stryker.precedence" with the TypeScript and JavaScript presets; the Go mutation runner is nitpicker\'s own',
    },
  ],
  [
    'coverage',
    {
      presets: [TYPESCRIPT, JAVASCRIPT],
      reason:
        "the test runner's coverage report, produced with nitpicker's options so the changed-line checks can read it",
    },
  ],
  [
    'dead-code',
    { presets: [TYPESCRIPT, JAVASCRIPT], reason: 'covered by "tools.knip.precedence"' },
  ],
  ['entry-points', { presets: [TYPESCRIPT, JAVASCRIPT], reason: OWN_ANALYZER }],
  ['coding-standards', { presets: [TYPESCRIPT, JAVASCRIPT], reason: OWN_ANALYZER }],
  [
    'dependency-architecture',
    {
      presets: [TYPESCRIPT, JAVASCRIPT],
      reason: 'covered by "tools.dependency-cruiser.precedence"',
    },
  ],
  [
    'duplicates',
    {
      presets: ['java', KOTLIN, PYTHON, TYPESCRIPT, JAVASCRIPT],
      reason: 'covered by "tools.jscpd.precedence"',
    },
  ],
  ['deadcode', { presets: ['go'], reason: GO_PINNED_LINTER }],
  [
    'vet',
    {
      presets: ['go'],
      reason: 'go vet runs as the toolchain ships it, with the build tags from "go.buildTags"',
    },
  ],
  ['go-rules', { presets: ['go'], reason: OWN_ANALYZER }],
  ['python-rules', { presets: [PYTHON], reason: OWN_ANALYZER }],
  [
    'revive',
    {
      presets: ['go'],
      reason:
        'runs as a library with one fixed setting per configurable rule, so a project revive.toml is not read; an exception with a reason (the "revive/<rule>" finding) is the route for code that is right',
    },
  ],
  [
    'gosec',
    {
      presets: ['go'],
      reason:
        'runs every rule with fixed limits, so a project .gosec.json or #nosec comment is not read; an exception with a reason (the "gosec/<rule>" finding) is the route for code that is right',
    },
  ],
  [
    'ruff-format',
    { presets: [PYTHON], reason: 'the format check of ruff, covered by "tools.ruff.precedence"' },
  ],
  [
    'test-console',
    {
      presets: [PYTHON],
      reason:
        'reads the console output of the test run, which has no config of its own; the run follows "tools.tests.precedence"',
    },
  ],
  [
    'rustfmt',
    {
      presets: [RUST],
      reason:
        "runs as the project's toolchain ships it and reads the project's own rustfmt.toml, so the project's settings always apply",
    },
  ],
  [
    'clippy',
    {
      presets: [RUST],
      reason:
        'runs with the preset\'s lint set on the command line; the project\'s clippy.toml settings (such as disallowed-methods) still apply, and an exception with a reason (the "clippy/<lint>" finding) is the route for code that is right',
    },
  ],
  [
    'rustc',
    {
      presets: [RUST],
      reason:
        'the compiler\'s own warnings from the same build as clippy; an exception with a reason (the "rustc/<lint>" finding) is the route for code that is right',
    },
  ],
  [
    'build',
    {
      presets: [RUST],
      reason: 'the compile errors of the clippy build; code that does not compile has no setting',
    },
  ],
  ...GO_LINT_TOOLS.filter(
    (tool) => !['vet', 'staticcheck', 'go-rules', 'deadcode', 'revive', 'gosec'].includes(tool),
  ).map((tool): [string, Exemption] => [tool, { presets: ['go'], reason: GO_PINNED_LINTER }]),
]);

export function precedenceExemption(tool: string): Exemption | undefined {
  return PRECEDENCE_EXEMPT_TOOLS.get(tool);
}

export function precedenceExemptions(): [string, Exemption][] {
  return [...PRECEDENCE_EXEMPT_TOOLS];
}
