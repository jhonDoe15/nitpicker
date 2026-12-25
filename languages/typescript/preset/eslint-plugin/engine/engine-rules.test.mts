import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { ENGINE_PLUGIN_RULES, PLUGIN_RULE_PREFIX } from './engine-rules.mts';
import { engineSettings } from './engine-requests.mts';

const root = process.cwd();
const { temporaryRoot } = useGitFixtures();

function settingsOf(
  rules: Readonly<Record<string, unknown>>,
  filename = path.join(root, 'src/a.ts'),
  projectRoot = root,
): string[] {
  return engineSettings({
    rules,
    filename,
    chosen: new Set(Object.keys(rules)),
    project: { root: projectRoot, environment: {} },
  });
}

function condition(rule: string, kind: string): (value: string, filename: string) => boolean {
  const found = ENGINE_PLUGIN_RULES.get(rule)?.conditions?.[kind];
  if (found === undefined) {
    throw new Error(`${rule} has no ${kind} condition`);
  }
  return found;
}

function testSourcesSetting(name: string): unknown {
  const setting: unknown = expect.stringMatching(
    new RegExp(`^${name}\\.test-sources=.+test-sources\\.tsv$`, 'u'),
  );
  return setting;
}

describe('facts the engine rules get from the project', () => {
  it('gives the defaults when a rule has no options', () => {
    const rules = Object.fromEntries(
      [...ENGINE_PLUGIN_RULES]
        .filter(([, rule]) => rule.facts !== undefined)
        .map(([name]) => [`${PLUGIN_RULE_PREFIX}${name}`, 'error']),
    );

    const directory = temporaryRoot('nitpicker-engine-defaults-');
    const filename = path.join(directory, 'src', 'a.ts');
    mkdirSync(path.dirname(filename));
    writeFileSync(filename, '');
    writeFileSync(path.join(directory, 'package.json'), '{}');

    expect(settingsOf(rules, filename, directory)).toEqual([
      'contract-infrastructure-type.feature=',
      'no-assertion-in-loop.assertion-function-names=[]',
      'no-check-then-write.orms=[]',
      'no-check-then-write.opens-transactions=[]',
      `no-copied-constant.root=${directory}`,
      'no-copy-pasted-tests.each-case=give each case its own test with it.each',
      'no-git-repository-per-test.shared-setup-hook=beforeAll',
      'no-interval-polling-in-tests.poll-instead=vi.waitFor / expect.poll',
      'no-interval-polling-in-tests.fixture=false',
      ...['no-io-in-loop', 'no-lookup-per-element'].map(testSourcesSetting),
      'no-multiple-collection-joins.load-strategy=version-default',
      ...[
        'no-query-per-parent',
        'no-remote-call-in-transaction',
        'no-remote-call-under-lock',
        'no-retry-without-idempotency',
        'no-dual-write',
        'no-stale-retry-after-conflict',
        'no-unisolated-job-loop',
      ].map(testSourcesSetting),
      'no-production-console.streams-allowed=false',
      'no-branch-in-composition-root.composition-root=false',
      'no-process-access-outside-composition-root.composition-root=false',
      'no-process-access-outside-composition-root.test-setup=false',
      'no-process-access-outside-composition-root.allow-import-meta-env=',
      'no-process-access-outside-composition-root.allow-bundler-env=',
      'no-managed-resource-construction-outside-composition-roots.composition-root=false',
      'no-service-locator.root-file=false',
      'no-server-or-worker-per-test.shared-setup-hook=beforeAll',
      'no-test-helpers-in-source.path=src/a.ts',
      'no-test-helpers-in-source.colocated=false',
      'no-test-helpers-in-source.test-root=test',
      'no-unhandled-void-promise.runners=[]',
      'no-unfiltered-soft-delete-read.orms=[]',
      'no-unfiltered-soft-delete-read.filters=[]',
      'no-unknown-in-domain.jsdoc=false',
      expect.stringMatching(/^no-unknown-in-domain\.phrase=./u),
      'no-unatomic-writes.orms=[]',
      'no-unatomic-writes.opens-transactions=[]',
      'no-unsafe-deserialization.yaml-major=',
      'no-uncoerced-request-input.casts-only=',
      'no-untrimmed-request-text.global-trimmer=false',
      'no-route-without-auth.entries=[]',
      'no-sql-string-building.sql-library=',
      'preserve-error-cause.options={}',
      'require-http-timeout.fetch=',
      'require-http-timeout.node-fetch-timeout=',
      'require-http-timeout.project-defaults=',
      'report-module-load-effects.common-js-exports=false',
      'strict-boolean-expressions.options={}',
      expect.stringMatching(/^structured-catch-logging\.logger-shapes=/u),
      expect.stringMatching(/^test-must-use-production-runtime\.exempt=(?:true|false)$/u),
      expect.stringMatching(/^test-must-use-production-runtime\.helper-file=./u),
      'bounded-container-teardown.fixture=false',
      'container-pause-requires-finally-unpause.fixture=false',
      'integration-test-uses-approved-harness.integration=false',
      'integration-test-uses-approved-harness.approved-functions=null',
      'integration-test-uses-approved-harness.approved-subprocesses=null',
      'fake-timers-require-restore.globals=false',
      'fake-timers-require-restore.envs=false',
      'no-first-test-charged-setup.shared-setup-hook=beforeAll',
      'no-fixed-sleep-synchronization.wait-on-condition=vi.waitFor or expect.poll',
      'no-fixed-sleep-synchronization.advance-fake-time=vi.advanceTimersByTime',
      'no-fixed-sleep-synchronization.fixture=false',
      'no-partial-output-assertion.whole-output=`toEqual` or `toBe`',
      expect.stringMatching(/^no-partial-output-assertion\.fragment-forms=`toContain`/u),
      'no-partial-output-assertion.whole-value=`toEqual`',
      expect.stringMatching(/^no-partial-output-assertion\.partial-forms=`toMatchObject`/u),
      'no-partial-output-assertion.varied-field=Use `expect.any(Type)` for a field that varies.',
      'no-real-time-random-or-network.fake-clock=`vi.useFakeTimers()` and `vi.setSystemTime(...)`',
      'no-real-time-random-or-network.fix-random=`vi.spyOn(Math, "random")`',
      'no-real-time-random-or-network.network=false',
      'no-uncleared-shared-mock.restores-all=false',
      'no-uncollected-tests.collect-it=Rename it `*.test.ts` (or `*.spec.ts`).',
      'no-uncollected-tests.collected=false',
      'no-unused-dom-environment.runnable=false',
      'no-worker-state-in-concurrent-tests.concurrent=false',
      'no-raised-test-timeout.test-ceiling=10000',
      'no-raised-test-timeout.hook-ceiling=10000',
      'require-test-process-timeout.timeout=10000',
      `untested-round-trip.root=${directory}`,
      'no-comments.jsdoc-types=false',
      'no-comments.suppressions-only=false',
      'no-comments.validation=zod',
      'file-name-casing.casing=kebab-case',
      'file-name-casing.folder=false',
      'file-name-casing.generated=false',
      'no-tri-state-boolean.jsdoc=false',
      'no-compatibility-shim.jsdoc=false',
      'no-handwritten-boundary-guard.jsdoc=false',
      'no-handwritten-boundary-guard.phrase=a zod schema',
      'no-handwritten-boundary-guard.example=schema.parse or schema.safeParse',
      'no-handwritten-boundary-guard.call=schema.safeParse',
      expect.stringMatching(/^no-handwritten-boundary-guard\.libraries=\[\{"anyReceiver":/u),
      'no-module-level-mutable-state.composition-root=false',
      'no-undefined-only-env-check.composition-root=false',
      'no-unknown-main-folder.source-roots=null',
      'no-unknown-main-folder.react=false',
      expect.stringMatching(/^no-dropped-log-arguments\.loggers=\[/u),
      expect.stringMatching(/^no-interpolated-log-message\.loggers=\[/u),
      'no-promise-chain.bans=[]',
      'no-default-export.bans=[]',
      'no-null.bans=[]',
      'no-placeholder-implementation.production=true',
      expect.stringMatching(/^no-ui-framework-in-domain\.frameworks=\^\(\?:react\|/u),
      'no-ui-framework-in-domain.through-shared={}',
      'no-sequential-independent-reads.orms=[]',
      'timeout-abandons-operation.fetch=',
      'timeout-abandons-operation.node-fetch-timeout=',
      testSourcesSetting('unbounded-fan-out'),
      'react-single-styling-approach.approach=',
      'effect-no-manual-error-tag.effect=false',
      'effect-no-manual-tag-comparison.effect=false',
      'effect-no-manual-tagged-construction.effect=false',
      'effect-no-service-constructor-imports.effect=false',
      'effect-prefer-match.effect=false',
      'cognitive-complexity.max=15',
      'no-magic-numbers.options={}',
      'naming-convention.options=[]',
      'require-atomic-updates.allowProperties=false',
      'require-atomic-updates.globals=',
    ]);
  });

  it('passes the rule options on', () => {
    const rules = {
      'nitpicker/cognitive-complexity': ['error', 25],
      'nitpicker/no-test-helpers-in-source': ['error', { testRoot: 'spec', colocated: true }],
      'nitpicker/no-production-console': ['error', { allowStandardStreams: true }],
      'nitpicker/no-assertion-in-loop': ['error', { assertionFunctionNames: ['check'] }],
      'nitpicker/preserve-error-cause': ['error', { wrap: true }],
      'nitpicker/no-unhandled-void-promise': ['error', { runners: ['vitest'] }],
      'nitpicker/report-module-load-effects': ['error', { commonJsExports: true }],
      'nitpicker/no-unsafe-deserialization': ['error', { yamlMajor: 3 }],
      'nitpicker/no-route-without-auth': ['error', { entries: ['route__requireAuth'] }],
      'nitpicker/no-sql-string-building': ['error', { sqlLibrary: 'kysely' }],
      'nitpicker/require-http-timeout': [
        'error',
        { fetch: false, nodeFetchTimeout: false, projectDefaults: ['axios', 'got'] },
      ],
    };

    expect(settingsOf(rules)).toEqual([
      'cognitive-complexity.max=25',
      'no-test-helpers-in-source.path=src/a.ts',
      'no-test-helpers-in-source.colocated=true',
      'no-test-helpers-in-source.test-root=spec',
      'no-production-console.streams-allowed=true',
      'no-assertion-in-loop.assertion-function-names=["check"]',
      'preserve-error-cause.options={"wrap":true}',
      'no-unhandled-void-promise.runners=["vitest"]',
      'report-module-load-effects.common-js-exports=true',
      'no-unsafe-deserialization.yaml-major=3',
      'no-route-without-auth.entries=["route__requireAuth"]',
      'no-sql-string-building.sql-library=kysely',
      'require-http-timeout.fetch=false',
      'require-http-timeout.node-fetch-timeout=false',
      'require-http-timeout.project-defaults=axios,got',
    ]);
  });

  it('tells the composition-root rules which files are roots and what the process rule allows', () => {
    const rules = {
      'nitpicker/no-branch-in-composition-root': [
        'error',
        { compositionRootPattern: '^.*/src/a\\.ts$' },
      ],
      'nitpicker/no-process-access-outside-composition-root': [
        'error',
        { allowImportMetaEnv: true, allowBundlerEnv: false },
      ],
      'nitpicker/no-service-locator': ['error', { entryPoints: ['src/a.ts'] }],
    };

    expect(settingsOf(rules)).toEqual([
      'no-branch-in-composition-root.composition-root=true',
      'no-process-access-outside-composition-root.composition-root=false',
      'no-process-access-outside-composition-root.test-setup=false',
      'no-process-access-outside-composition-root.allow-import-meta-env=true',
      'no-process-access-outside-composition-root.allow-bundler-env=false',
      'no-service-locator.root-file=true',
    ]);
    expect(settingsOf(rules, `${root}/src/domain/app.ts`)).toEqual([
      'no-branch-in-composition-root.composition-root=false',
      'no-process-access-outside-composition-root.composition-root=false',
      'no-process-access-outside-composition-root.test-setup=false',
      'no-process-access-outside-composition-root.allow-import-meta-env=true',
      'no-process-access-outside-composition-root.allow-bundler-env=false',
      'no-service-locator.root-file=false',
    ]);
    expect(settingsOf(rules, `${root}/src/main.ts`)).toEqual([
      'no-branch-in-composition-root.composition-root=true',
      'no-process-access-outside-composition-root.composition-root=true',
      'no-process-access-outside-composition-root.test-setup=false',
      'no-process-access-outside-composition-root.allow-import-meta-env=true',
      'no-process-access-outside-composition-root.allow-bundler-env=false',
      'no-service-locator.root-file=true',
    ]);
  });

  it.each(['src/setupTests.ts', 'src/init.ts', 'src/unit.test.ts'])(
    'allows environment writes in %s',
    (file) => {
      const directory = temporaryRoot('nitpicker-process-setup-');
      writeFileSync(
        path.join(directory, 'vitest.config.ts'),
        "export default { test: { setupFiles: ['./src/init.ts'] } };",
      );
      const rules = { 'nitpicker/no-process-access-outside-composition-root': 'error' };
      expect(settingsOf(rules, path.join(directory, file), directory)).toEqual([
        'no-process-access-outside-composition-root.composition-root=false',
        'no-process-access-outside-composition-root.test-setup=true',
        'no-process-access-outside-composition-root.allow-import-meta-env=',
        'no-process-access-outside-composition-root.allow-bundler-env=',
      ]);
    },
  );

  it('tells the service-locator rule that a file matching its root pattern is a root', () => {
    const rules = {
      'nitpicker/no-service-locator': ['error', { compositionRootPattern: '/jobs/run\\.ts$' }],
    };

    expect(settingsOf(rules, `${root}/src/jobs/run.ts`)).toEqual([
      'no-service-locator.root-file=true',
    ]);
  });

  it('tells the request-text rule that the project trims request text in one place', () => {
    const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-trimmer-')));
    mkdirSync(path.join(directory, 'src'));
    writeFileSync(path.join(directory, 'package.json'), '{}');
    const registration = ['app.useGlobalPipes', '(new TrimPipe());'].join('');
    writeFileSync(path.join(directory, 'src/main.ts'), registration);
    const rules = { 'nitpicker/no-untrimmed-request-text': 'error' };
    try {
      expect(settingsOf(rules, path.join(directory, 'src/a.ts'))).toEqual([
        'no-untrimmed-request-text.global-trimmer=true',
      ]);
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });
});

type ProjectFiles = Readonly<Record<string, string>>;

function answerIn(files: ProjectFiles, ask: (text: string, file: string) => boolean): boolean {
  const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-project-')));
  mkdirSync(path.join(directory, 'src'));
  for (const [name, text] of Object.entries(files)) {
    writeFileSync(path.join(directory, name), text);
  }
  try {
    return ask('', path.join(directory, 'src/panel.tsx'));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

describe('conditions the engine asks about', () => {
  it('asks whether a test runs an inverse pair on its own output', () => {
    const untested = condition('untested-round-trip', 'untested-pair');
    const directory = temporaryRoot('nitpicker-engine-round-trips-');
    mkdirSync(path.join(directory, 'test'));
    writeFileSync(
      path.join(directory, 'test/codec.test.ts'),
      "it('round-trips', () => { expect(decodeToken(encodeToken('a'))).toBe('a'); });",
    );

    expect([
      untested(JSON.stringify([directory, 'encodeToken', 'decodeToken']), 'src/codec.ts'),
      untested(JSON.stringify([directory, 'encodeName', 'decodeName']), 'src/codec.ts'),
    ]).toEqual([false, true]);
  });

  it('tells production sources from tests, fixtures and dependencies', () => {
    const production = condition('no-copied-constant', 'production-source');
    const other = condition('no-copied-constant', 'non-production-source');
    const paths = [
      'src/a.ts',
      'test/a.ts',
      'src/a.test.ts',
      'src/fixtures/a.ts',
      'node_modules/x/a.ts',
    ];

    expect(paths.map((file) => production(file, file))).toEqual([true, false, false, false, false]);
    expect(paths.map((file) => other(file, file))).toEqual([false, true, true, true, true]);
  });

  it('answers module and stylesheet questions', () => {
    const productionModule = condition('no-internal-module-mocks', 'production-module');
    const notStylesheet = condition('report-module-load-effects', 'not-stylesheet');
    const notRuntime = condition('test-must-use-production-runtime', 'not-production-runtime');
    const notBrowser = condition('test-must-use-production-runtime', 'not-browser-test-module');

    expect([
      productionModule('../src/a', path.join(root, 'test/a.test.ts')),
      productionModule('vitest', 'a.ts'),
    ]).toEqual([true, false]);
    expect([notStylesheet('./a.css', 'a.ts'), notStylesheet('./a', 'a.ts')]).toEqual([false, true]);
    expect([
      notRuntime('../src/a', path.join(root, 'test/a.test.ts')),
      notRuntime('node:fs', 'test/a.test.ts'),
    ]).toEqual([false, true]);
    expect([notBrowser('@playwright/test', 'a.ts'), notBrowser('vitest', 'a.ts')]).toEqual([
      false,
      true,
    ]);
  });

  it('tells the mutation rule whether the project sets one error handler for every mutation', () => {
    const noCentralHandler = condition(
      'react-mutation-drops-failure',
      'no-central-mutation-handler',
    );
    const answerFor = (client: string | undefined): boolean => {
      const directory = realpathSync(
        mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-mutations-')),
      );
      mkdirSync(path.join(directory, 'src'));
      writeFileSync(path.join(directory, 'package.json'), '{}');
      if (client !== undefined) {
        writeFileSync(path.join(directory, 'src/client.ts'), client);
      }
      try {
        return noCentralHandler('', path.join(directory, 'src/panel.tsx'));
      } finally {
        rmSync(directory, { recursive: true, force: true });
      }
    };

    expect([
      answerFor(undefined),
      answerFor('export const cache = new MutationCache({ onError: report });'),
    ]).toEqual([true, false]);
  });

  it('tells the use-promise rule whether the project renders on the client', () => {
    const rendersOnClient = condition('react-no-uncached-use-promise', 'renders-on-client');
    const answerFor = (files: ProjectFiles): boolean => answerIn(files, rendersOnClient);

    expect([
      answerFor({ 'package.json': '{}' }),
      answerFor({ 'package.json': '{"dependencies":{"next":"1.0.0"}}' }),
      answerFor({ 'package.json': '{}', 'src/client.tsx': "'use client';\nexport const a = 1;\n" }),
    ]).toEqual([true, false, false]);
  });

  it('tells the i18next rule whether the project turns value escaping off', () => {
    const escapes = condition('react-i18next-escape-value', 'i18next-escapes');
    const answerFor = (files: ProjectFiles): boolean => answerIn(files, escapes);
    const withI18next = '{"dependencies":{"react-i18next":"1.0.0"}}';

    expect([
      answerFor({ 'package.json': '{}' }),
      answerFor({ 'package.json': withI18next }),
      answerFor({
        'package.json': withI18next,
        'src/i18n.ts': 'export const options = { interpolation: { escapeValue: false } };\n',
      }),
    ]).toEqual([false, true, false]);
  });

  it('keeps the boolean flag rule on the engine unless the jsdoc option is set', () => {
    const supports = ENGINE_PLUGIN_RULES.get('no-boolean-flag-parameter')?.supports;

    expect([
      supports?.([]),
      supports?.([null]),
      supports?.([{}]),
      supports?.([{ jsdoc: false }]),
      supports?.([{ jsdoc: true }]),
    ]).toEqual([true, true, true, true, false]);
  });
});
