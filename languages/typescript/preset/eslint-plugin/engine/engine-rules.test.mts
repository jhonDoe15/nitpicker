import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { readJsonFile } from '../../../../../shared/filesystem.mts';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { fieldsOf } from '../../../../../shared/values/readers.mts';
import { ENGINE_PLUGIN_RULES, PLUGIN_RULE_PREFIX } from './engine-rules.mts';
import { projectDescription } from './project-description.mts';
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

const ASKING = [...ENGINE_PLUGIN_RULES]
  .filter(([, { asks }]) => asks === true)
  .map(([name]) => name);

describe('facts the engine rules get from the project', () => {
  it('gives the defaults when a rule has no options', () => {
    const rules = Object.fromEntries(
      [...ENGINE_PLUGIN_RULES]
        .filter(([, { asks, facts, settings }]) => (asks ?? facts ?? settings) !== undefined)
        .map(([name]) => [`${PLUGIN_RULE_PREFIX}${name}`, 'error']),
    );

    const directory = temporaryRoot('nitpicker-engine-defaults-');
    const filename = path.join(directory, 'src', 'a.ts');
    mkdirSync(path.dirname(filename));
    writeFileSync(filename, '');
    writeFileSync(path.join(directory, 'package.json'), '{}');

    const [project = '', ...settings] = settingsOf(rules, filename, directory);
    const asked = settings.filter((setting) => setting.startsWith('facts:'));

    expect(project).toMatch(/^project=.+project\.json$/u);
    expect(asked).toEqual(ASKING.map((name) => `facts:${name}=[]`));
    expect(settings.filter((setting) => !asked.includes(setting))).toEqual([
      'no-assertion-in-loop.assertion-function-names=[]',
      'no-check-then-write.orms=[]',
      'no-check-then-write.opens-transactions=[]',
      `no-copied-constant.root=${directory}`,
      'no-copy-pasted-tests.each-case=give each case its own test with it.each',
      'no-git-repository-per-test.shared-setup-hook=beforeAll',
      'no-interval-polling-in-tests.poll-instead=vi.waitFor / expect.poll',
      'no-process-access-outside-composition-root.allow-import-meta-env=',
      'no-process-access-outside-composition-root.allow-bundler-env=',
      'no-service-locator.entry-points=[]',
      'no-server-or-worker-per-test.shared-setup-hook=beforeAll',
      'no-test-helpers-in-source.colocated=false',
      'no-test-helpers-in-source.test-root=test',
      'no-unhandled-void-promise.runners=[]',
      'no-unfiltered-soft-delete-read.orms=[]',
      'no-unfiltered-soft-delete-read.filters=[]',
      'no-unknown-in-domain.jsdoc=false',
      'no-unatomic-writes.orms=[]',
      'no-unatomic-writes.opens-transactions=[]',
      'no-unsafe-deserialization.yaml-major=',
      'no-uncoerced-request-input.casts-only=',
      'no-route-without-auth.entries=[]',
      'no-sql-string-building.sql-library=',
      'preserve-error-cause.options={}',
      'require-http-timeout.fetch=',
      'require-http-timeout.node-fetch-timeout=',
      'require-http-timeout.project-defaults=',
      'report-module-load-effects.common-js-exports=false',
      'strict-boolean-expressions.options={}',
      expect.stringMatching(/^test-must-use-production-runtime\.helper-file=./u),
      'integration-test-uses-approved-harness.approved-functions=null',
      'integration-test-uses-approved-harness.approved-subprocesses=null',
      'fake-timers-require-restore.globals=false',
      'fake-timers-require-restore.envs=false',
      'no-first-test-charged-setup.shared-setup-hook=beforeAll',
      'no-fixed-sleep-synchronization.wait-on-condition=vi.waitFor or expect.poll',
      'no-fixed-sleep-synchronization.advance-fake-time=vi.advanceTimersByTime',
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
      `no-uncollected-tests.runner=${JSON.stringify(['vitest', directory])}`,
      'no-unused-dom-environment.runner=vitest',
      'no-unused-dom-environment.environment=',
      'no-unused-dom-environment.aliases=[]',
      'no-unused-dom-environment.setup=',
      'no-worker-state-in-concurrent-tests.concurrent=false',
      'no-boolean-flag-parameter.jsdoc=false',
      `untested-round-trip.root=${directory}`,
      'no-comments.jsdoc-types=false',
      'no-comments.suppressions-only=false',
      'no-comments.validation=zod',
      'no-tri-state-boolean.jsdoc=false',
      'no-compatibility-shim.jsdoc=false',
      'no-handwritten-boundary-guard.jsdoc=false',
      'no-unknown-main-folder.source-roots=null',
      'no-unknown-main-folder.react=false',
      'no-promise-chain.bans=[]',
      'no-default-export.bans=[]',
      'no-null.bans=[]',
      'no-sequential-independent-reads.orms=[]',
      'timeout-abandons-operation.fetch=',
      'timeout-abandons-operation.node-fetch-timeout=',
      'react-single-styling-approach.approach=',
      'cognitive-complexity.max=15',
      'no-magic-numbers.options={}',
      'naming-convention.options=[]',
      'require-atomic-updates.allowProperties=false',
      'require-atomic-updates.globals=',
      expect.stringMatching(/^no-ui-framework-in-domain\.frameworks=\^\(\?:react\|/u),
      'no-ui-framework-in-domain.through-shared={}',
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

    const settings = settingsOf(rules).slice(1);
    expect(settings.filter((setting) => !setting.startsWith('facts:'))).toEqual([
      'cognitive-complexity.max=25',
      'no-test-helpers-in-source.colocated=true',
      'no-test-helpers-in-source.test-root=spec',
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

  it('hands the options over with the question', () => {
    const rules = {
      'nitpicker/no-branch-in-composition-root': ['error', { compositionRootPattern: 'wiring' }],
      'nitpicker/no-process-access-outside-composition-root': ['error', { allowBundlerEnv: true }],
      'nitpicker/no-service-locator': ['error', { entryPoints: ['src/a.ts'] }],
    };

    expect(settingsOf(rules).slice(1)).toEqual([
      'facts:no-branch-in-composition-root=[{"compositionRootPattern":"wiring"}]',
      'no-process-access-outside-composition-root.allow-import-meta-env=',
      'no-process-access-outside-composition-root.allow-bundler-env=true',
      'facts:no-process-access-outside-composition-root=[{"allowBundlerEnv":true}]',
      'no-service-locator.entry-points=["src/a.ts"]',
      'facts:no-service-locator=[{"entryPoints":["src/a.ts"]}]',
    ]);
  });

  it('describes the project once, with what only nitpicker reads or resolves', () => {
    const directory = temporaryRoot('nitpicker-described-project-');
    const config = "export default { test: { setupFiles: ['./src/init.ts'] } };";
    writeFileSync(path.join(directory, 'vitest.config.ts'), config);
    writeFileSync(path.join(directory, 'notes.md'), '');
    const slow = { language: 'typescript', include: ['test/slow/**'], testDeclarationCeilingMs: 7 };
    const tests = { timeouts: { projects: { slow } } };
    const policy = path.join(directory, 'policy.json');
    writeFileSync(policy, JSON.stringify({ tools: { tests } }));
    const project = { root: directory, environment: { [HEAD_POLICY_ENV]: policy } };
    const file = projectDescription(project);
    const { listing, libraries, ...described } = fieldsOf(readJsonFile(file));

    expect(projectDescription({ ...project })).toBe(file);
    expect(projectDescription({ ...project, base: '/elsewhere' })).not.toBe(file);
    const notes = `${directory}/notes.md`;
    const listed = readFileSync(String(listing), 'utf8').split('\n');
    expect(listed.filter((name) => name === notes)).toEqual([notes]);
    expect(Object.keys(fieldsOf(libraries))).toEqual(['validation', 'logger']);
    expect(described).toEqual({
      root: directory,
      policy,
      setupFiles: ['src/init.ts'],
      timeouts: {
        tiers: {
          unit: { test: 10_000, hook: 10_000 },
          integration: { test: 180_000, hook: 300_000 },
        },
        parts: [
          {
            name: 'slow',
            include: ['test/slow/**'],
            tiers: { unit: { test: 7, hook: 10_000 }, integration: { test: 7, hook: 300_000 } },
          },
        ],
      },
    });
  });

  it('describes the project anew when a reused process rewrites the policy', () => {
    const directory = temporaryRoot('nitpicker-described-again-');
    const policy = path.join(directory, 'policy.json');
    const project = { root: directory, environment: { [HEAD_POLICY_ENV]: policy } };
    const files = ['{}', '{"generatedFiles":["src/a.ts"]}'].map((text) => {
      writeFileSync(policy, text);
      return projectDescription(project);
    });

    expect(new Set(files).size).toBe(2);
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

  it('answers whether the project trims request text in one place', () => {
    const untrimmed = condition('no-untrimmed-request-text', 'no-global-trimmer');
    const registration = ['app.useGlobalPipes', '(new TrimPipe());'].join('');
    const answerFor = (main: string): boolean =>
      answerIn({ 'package.json': '{}', 'src/main.ts': main }, untrimmed);

    expect([answerFor('export {};'), answerFor(registration)]).toEqual([true, false]);
  });

  it('answers whether an option names the file as an entry point', () => {
    const other = condition('no-service-locator', 'not-entry-point');

    expect([other('["src/a.ts"]', '/p/src/a.ts'), other('["src/a.ts"]', '/p/src/b.ts')]).toEqual([
      false,
      true,
    ]);
  });

  it('answers whether anything runs the tests of a file that the runner leaves out', () => {
    const uncollected = condition('no-uncollected-tests', 'not-collected');
    const directory = temporaryRoot('nitpicker-engine-collected-');
    mkdirSync(path.join(directory, 'test'));
    const suite = "it('runs', () => {});\n";
    writeFileSync(path.join(directory, 'test/a.test.ts'), "import './shared.ts';\n");
    writeFileSync(path.join(directory, 'test/shared.ts'), suite);
    writeFileSync(path.join(directory, 'test/lost.ts'), suite);
    const asked = JSON.stringify(['vitest', directory]);

    expect(
      ['shared.ts', 'lost.ts'].map((name) =>
        uncollected(asked, path.join(directory, 'test', name)),
      ),
    ).toEqual([false, true]);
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
});
