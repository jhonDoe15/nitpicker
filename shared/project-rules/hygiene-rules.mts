import type { LanguageColumns, RuleEntry } from './typed/rule-types.mts';

const REPOSITORY_HYGIENE = 'repository-hygiene';
const DEAD_CODE = 'dead-code';

export const HYGIENE_RULE_IDS = {
  committedEnvFile: 'committed-env-file',
  committedPrivateKey: 'committed-private-key',
  committedBinary: 'committed-binary',
  largeFile: 'large-file',
  committedBuildOutput: 'committed-build-output',
  committedMinifiedBundle: 'committed-minified-bundle',
  migrationOrder: 'migration-order',
  migrationHardcodedName: 'migration-hardcoded-name',
  migrationChanged: 'migration-changed',
  migrationNotNull: 'migration-not-null',
  testAssertsAMock: 'test-asserts-a-mock',
  startSchemaPush: 'start-schema-push',
  foreignKeyIndex: 'foreign-key-index',
  fieldLimitMismatch: 'field-limit-mismatch',
  muslDefaultAllocator: 'musl-default-allocator',
  lintCheckSuppressedEverywhere: 'lint-check-suppressed-everywhere',
  pmdXpathRuleMistake: 'pmd-xpath-rule-mistake',
  onlyEndToEndCovered: 'only-end-to-end-covered',
  newMemberHitsDefault: 'new-member-hits-default',
};

export const PACKAGE_RULE_IDS = {
  unusedDependency: 'unused-dependency',
  unlistedDependency: 'unlisted-dependency',
  unresolvedImport: 'unresolved-import',
};

export const HYGIENE_EXCEPTION_RULES: string[] = Object.values(HYGIENE_RULE_IDS);
export const PACKAGE_EXCEPTION_RULES: string[] = Object.values(PACKAGE_RULE_IDS);

export const LARGE_FILE_BYTES = 1024 * 1024;

const EVERY_LANGUAGE: LanguageColumns = {
  typescript: true,
  java: true,
  python: true,
  kotlin: true,
  go: true,
  rust: true,
};
const IMPORTS_COMPILE =
  'an import that resolves to no class is a compile error in the source sets the build compiles, which are the ones nitpicker reads, so the build fails and reports it before any analyzer runs';
const TYPESCRIPT_AND_PYTHON: LanguageColumns = {
  typescript: true,
  java: false,
  python: true,
  kotlin: false,
};
const GO_RESOLVES_IMPORTS =
  'the compiler rejects an import that no package provides, so it is a `build/compile-error` finding';

export const HYGIENE_RULES: RuleEntry[] = [
  {
    id: HYGIENE_RULE_IDS.committedEnvFile,
    check: REPOSITORY_HYGIENE,
    limit:
      'a committed `.env` file with secret values (templates and secret-manager references are fine)',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.committedPrivateKey,
    check: REPOSITORY_HYGIENE,
    limit:
      'a committed private key: a key file, or any text file holding a private-key block with key material (the marker text alone is not one), outside test and fixture folders',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.committedBinary,
    check: REPOSITORY_HYGIENE,
    limit:
      'a committed archive or compiled binary (`gradle-wrapper.jar` and a tarball that a package.json dependency spec names are allowed), outside test and fixture folders',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.largeFile,
    check: REPOSITORY_HYGIENE,
    limit: `a file larger than ${String(LARGE_FILE_BYTES / (1024 * 1024))} MB (lockfiles are exempt)`,
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.committedBuildOutput,
    check: REPOSITORY_HYGIENE,
    limit:
      'a committed build output folder (`dist`, `build`, `out`, `coverage`, `target` next to a project manifest; `.next`, `.nuxt`, `storybook-static`, `.turbo`, `.parcel-cache` anywhere)',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.committedMinifiedBundle,
    check: REPOSITORY_HYGIENE,
    limit:
      'a tracked `.js`, `.mjs`, `.cjs` or `.ts` file of at least 20 KB that looks minified (an average line over 500 characters, or one line holding over 90% of the bytes), outside build output, `node_modules`, vendored and test folders',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.migrationOrder,
    check: REPOSITORY_HYGIENE,
    limit:
      'a migration the change adds whose version sorts before (or with) the newest migration of its folder on the base branch (Flyway, Prisma, Drizzle, Knex, Kysely, TypeORM, MikroORM, Sequelize, golang-migrate, goose), or an Alembic or Django migration that follows a parent which already has a child on the base branch (two heads)',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.migrationHardcodedName,
    check: REPOSITORY_HYGIENE,
    limit:
      'a migration file that names the `public` schema (`public.table`), a database in `ALTER DATABASE` or a role in `OWNER TO`',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.migrationChanged,
    check: REPOSITORY_HYGIENE,
    limit:
      'a migration the base branch already has whose record the change breaks: an edit of a SQL migration, or a rename or delete the runner notices (Flyway, Prisma, sqlx)',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.migrationNotNull,
    check: REPOSITORY_HYGIENE,
    limit:
      'a SQL migration the change adds that fails on a PostgreSQL table with rows: a `NOT NULL` column with no default, or `SET NOT NULL` on a column it adds and never fills',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.foreignKeyIndex,
    check: REPOSITORY_HYGIENE,
    limit:
      'a foreign key that a migration adds (and no later migration drops), or a Prisma relation, with no index that starts with its columns, unless the project uses MySQL or MariaDB (which index foreign keys themselves)',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.fieldLimitMismatch,
    check: REPOSITORY_HYGIENE,
    limit:
      'a bounded string column (`VARCHAR(n)`, `@Column(length = n)`, Prisma `@db.VarChar(n)`, TypeORM, Drizzle, SQLAlchemy, GORM) written from a request with no validation bound at or below `n`, a validation bound or pattern that admits more than the column holds, or an OpenAPI or JSON Schema bound that disagrees with the validation of the same field',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.testAssertsAMock,
    check: REPOSITORY_HYGIENE,
    limit:
      'a Java test whose every assertion reads what a Mockito mock returns, so it passes whatever the code under test does',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.startSchemaPush,
    check: REPOSITORY_HYGIENE,
    limit:
      'a `start`, `prestart`, `serve` or `start:*` script (not `start:dev`, `start:local`, `start:watch`, `start:debug` or `start:test`) in `package.json`, or a script it runs, that pushes the ORM schema (`prisma db push`, `prisma migrate dev`, `drizzle-kit push`, `typeorm schema:sync`, `mikro-orm schema:update`)',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.muslDefaultAllocator,
    check: REPOSITORY_HYGIENE,
    limit:
      "a Rust binary crate that runs work on several threads (`rayon`, `threadpool`, `tokio` with the multi-thread runtime, or `std::thread` in its own or its path dependencies' sources) and is built for a `*-musl` target (named in a workflow, `.cargo/config.toml`, a Dockerfile or a build script next to a `cargo build`, or an Alpine Rust image) with no `#[global_allocator]` for that target",
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.lintCheckSuppressedEverywhere,
    check: REPOSITORY_HYGIENE,
    limit:
      "a Checkstyle `<suppress>` that matches every file (`files` of `.`, `.*` or `.+`, no `lines` or `columns`) for a module the project's Checkstyle configuration enables, or a PMD ruleset that includes a rule and excludes every file (`<exclude-pattern>.*</exclude-pattern>`) or sets its `violationSuppressRegex` to `.*`",
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.pmdXpathRuleMistake,
    check: REPOSITORY_HYGIENE,
    limit:
      'a project-owned PMD XPath rule that names an element the PMD 7 Java tree has no node type for (it selects nothing), scans from the document root inside a predicate (a `//X` path or `ancestor::CompilationUnit//` in `[...]`; a cheap `/CompilationUnit/X` child path is not reported), or applies a single-item function (`string`, `lower-case`, `starts-with`, `contains`, `matches`, `normalize-space`...) or `eq`/`ne` to an unguarded `FormalParameters/FormalParameter`, `ArgumentList/*`, `ClassBody/*` or `Block/*` path',
    enforcedBy: EVERY_LANGUAGE,
  },
  {
    id: HYGIENE_RULE_IDS.onlyEndToEndCovered,
    check: REPOSITORY_HYGIENE,
    limit:
      'a line that end-to-end tests run and unit and integration tests measure and never run, read from the coverage reports in `NITPICKER_TEST_LAYERS`; never fails',
    enforcedBy: EVERY_LANGUAGE,
    reportOnly: true,
  },
  {
    id: HYGIENE_RULE_IDS.newMemberHitsDefault,
    check: REPOSITORY_HYGIENE,
    limit:
      'Java and TypeScript files: a `switch` whose silent `default` takes a member that the change adds to an enum, or in TypeScript to a union of texts, when the switch names every earlier member and already had the same default on the base; a default that throws, logs, checks exhaustiveness, works with the value itself or shares its arm with a named member is left alone, and so is a value whose declared type cannot be followed to the enum or union; needs a base, never fails',
    enforcedBy: EVERY_LANGUAGE,
    reportOnly: true,
  },
  {
    id: PACKAGE_RULE_IDS.unusedDependency,
    check: DEAD_CODE,
    limit:
      "a dependency in package.json (Python: in the project's dependency files; Go: a `require` that `go mod tidy` removes; Rust: a Cargo.toml dependency that cargo-machete finds no use of; Java and Kotlin: a dependency declared for the main sources that no main class uses, reported as `dependencies/unused-declared-dependency`) that nothing imports or runs",
    enforcedBy: { ...TYPESCRIPT_AND_PYTHON, java: true, kotlin: true, go: true, rust: true },
  },
  {
    id: PACKAGE_RULE_IDS.unlistedDependency,
    check: DEAD_CODE,
    limit:
      "an import of a package that package.json (Python: the project's dependency files; Go: a direct `require` that `go mod tidy` adds) does not list",
    enforcedBy: { ...TYPESCRIPT_AND_PYTHON, go: true },
  },
  {
    id: PACKAGE_RULE_IDS.unresolvedImport,
    check: DEAD_CODE,
    limit: 'an import that resolves to no file and no package',
    enforcedBy: TYPESCRIPT_AND_PYTHON,
    notApplicable: { java: IMPORTS_COMPILE, kotlin: IMPORTS_COMPILE, go: GO_RESOLVES_IMPORTS },
  },
];

export const CHANGE_HISTORY_TOOL = 'change-history';

export const HISTORY_RULE_IDS = {
  coChange: 'co-change',
};

export const HISTORY_EXCEPTION_RULES: string[] = Object.values(HISTORY_RULE_IDS);

export const CO_CHANGE_DEFAULTS = {
  commits: 300,
  minSupport: 5,
  minConfidence: 0.6,
  maxCommitFiles: 30,
};

export const CO_CHANGE_LIMITS = {
  maxCommits: 2000,
  minHistory: 20,
  minSupport: 2,
  minCommitFiles: 2,
  maxCommitFiles: 100,
};

export const CO_CHANGE_EXAMPLES = 3;

const PERCENT = 100;

export const HISTORY_RULES: RuleEntry[] = [
  {
    id: HISTORY_RULE_IDS.coChange,
    check: CHANGE_HISTORY_TOOL,
    limit: [
      'two folders of production code that changed together in at least',
      `${String(CO_CHANGE_DEFAULTS.minSupport)} of the last ${String(CO_CHANGE_DEFAULTS.commits)} commits`,
      `and in at least ${String(CO_CHANGE_DEFAULTS.minConfidence * PERCENT)}% of the commits of the less-changed one`,
      `(only edits of production code count, and commits of more than ${String(CO_CHANGE_DEFAULTS.maxCommitFiles)} files are ignored);`,
      'opt-in with `history.coChange`, never fails',
    ].join(' '),
    enforcedBy: EVERY_LANGUAGE,
    reportOnly: true,
  },
];
