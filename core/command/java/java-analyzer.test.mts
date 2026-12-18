import { readdirSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { createJavaAnalyzer } from '../../../languages/java/adapters/java-analyzer.mts';
import {
  INTERNAL_ERROR_RULE as internalErrorRule,
  analyzeJavaSnapshot as analyzeSnapshot,
} from '../../../languages/java/adapters/java-runner.mts';
import { JAVA_TOOLS } from '../../../languages/java/catalog/gradle-presets.mts';
import { commit, fixtureGit } from '../../diff/git/test-support/git-repository.mts';
import { useGradleFixtures } from './test-support/java-cli-harness.mts';
import { fakeGradleRun as fakeGradleTools } from '../../../languages/java/adapters/test-support/in-process-gradle.mts';
import { labelsOf, linkSentence } from '../test-support/report-readers.mts';
import { fieldOf, listOf, textOf } from '../../../shared/values/readers.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { callUntyped } from '../../../languages/java/adapters/typed/java-values.mts';
import { reportFromAnalyzerOutput } from '../../diff/execution/report/analyzer-report.mts';
import { failedModuleFindings } from '../../../languages/java/maven/reactor/failed-modules.mts';
import { skippedModuleFindings } from '../../../languages/java/adapters/gradle-wrapper/partial/failed-tool-tasks.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['java']);

type SnapshotOptions = {
  readonly gradle?: string;
  readonly spawn?: unknown;
  readonly policy?: object;
};

const INTERNAL_ERROR_RULE: string = internalErrorRule;
function analyzeJavaSnapshot(
  projectRoot: string,
  options: SnapshotOptions,
): { readonly findings: readonly unknown[] } {
  return {
    findings: listOf(fieldOf(callUntyped(analyzeSnapshot, projectRoot, options), 'findings')),
  };
}
const fakeGradleRun: { readonly gradle: string; readonly spawn: unknown } = fakeGradleTools;
const compileKotlinFailed: unknown = expect.stringContaining('compileKotlin failed');

const { kotlinRepository, run, temporaryRoot } = useGradleFixtures(nitpickerCli);

describe('Gradle failures of the kotlin analyzer', () => {
  const kotlinToolError = (snapshot: string): unknown[] => [
    expect.objectContaining({
      tool: 'kotlin',
      snapshot,
      rule: 'gradle-failure',
      message: compileKotlinFailed,
    }),
  ];
  it('reports a Gradle failure on head as a kotlin tool error', async () => {
    const root = kotlinRepository();
    writeFiles(root, { GRADLE_FAIL: 'compileKotlin failed\n' });
    commit(root, 'break the build');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(result.json('tool-errors.json')).toEqual(kotlinToolError('head'));
  });
  it('reports a Gradle failure on base as a kotlin tool error', async () => {
    const root = kotlinRepository({ GRADLE_FAIL: 'compileKotlin failed\n' });
    fixtureGit(root, ['rm', '-q', 'GRADLE_FAIL']);
    commit(root, 'fix the build');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(result.json('tool-errors.json')).toEqual(kotlinToolError('base'));
  });
});
describe('Kotlin analyzer', () => {
  it('is named kotlin, declares the Kotlin tools and starts the runner with the kotlin preset', () => {
    const analyzer = createJavaAnalyzer({ kotlin: true });
    const invocation = analyzer.createInvocation({
      projectRoot: '/project',
      toolRoot: '/tool',
      mutationScope: undefined,
    });

    expect(analyzer.name).toBe('kotlin');
    expect(analyzer.reportedTools).toEqual([
      ...JAVA_TOOLS,
      'facts',
      'build',
      'tests',
      'custom-rules',
      'maven',
      'gradle',
      'detekt',
      'ktlint',
      'ktfmt',
      'kotlin-source',
      'kotlinc',
    ]);
    expect(invocation.args.slice(-2)).toEqual(['--preset', 'kotlin']);
    expect(createJavaAnalyzer().name).toBe('java');
    expect(createJavaAnalyzer().reportedTools).not.toContain('detekt');
  });
  it('maps a failing Gradle run to one tool-error finding of the kotlin analyzer', () => {
    const root = temporaryRoot('nitpicker-kotlin-unit-');
    writeFiles(root, { GRADLE_FAIL: 'detekt crashed\n' });

    const { findings } = analyzeJavaSnapshot(root, {
      ...fakeGradleRun,
      policy: { preset: 'kotlin' },
    });

    expect(findings).toEqual([
      {
        tool: 'kotlin',
        rule: 'gradle-failure',
        path: '.',
        identity: 'gradle-failure',
        message: `Kotlin preset failed on your change: detekt crashed. ${linkSentence('gradleFails')}`,
        classification: 'tool-error',
      },
    ]);
  });
});
describe('a build without a project that applies the plugin', () => {
  it.each([
    [
      'kotlin',
      'org.jetbrains.kotlin.jvm, org.jetbrains.kotlin.multiplatform or org.jetbrains.kotlin.android',
    ],
    ['java', 'java'],
  ])('is a tool error naming the plugin for the %s preset', (preset, plugin) => {
    const root = temporaryRoot('nitpicker-no-reports-');
    writeFiles(root, { NO_REPORTS: '' });

    const { findings } = analyzeJavaSnapshot(root, { ...fakeGradleRun, policy: { preset } });

    expect(findings).toEqual([
      {
        tool: preset,
        rule: 'gradle-failure',
        path: '.',
        identity: 'gradle-failure',
        message: `The ${preset} preset found no Gradle project that applies the ${plugin} plugin. ${linkSentence('gradleFails')}`,
        classification: 'tool-error',
      },
    ]);
  });
});
const PINNED_TOOLS = [
  'pmd',
  'forbiddenapis',
  'spotbugs',
  'findSecBugs',
  'googleJavaFormat',
  'palantirJavaFormat',
  'jacoco',
  'checkstyle',
  'lizard',
  'pitest',
  'pitestJunit5',
  'pitestTestng',
  'archunit',
  'asm',
  'detekt',
  'detektKotlin',
  'ktlint',
  'ktfmt',
  'kotlinCompiler',
  'errorProne',
  'nullAway',
  'jscpd',
];

describe('Java analyzer', () => {
  it('records the pinned tool versions and a stable configuration hash', () => {
    const analyzer = createJavaAnalyzer();

    expect(analyzer.version).toMatch(
      new RegExp(`^${PINNED_TOOLS.map((tool) => `${tool}@[\\d.]+`).join(';')}$`),
    );
    expect(createJavaAnalyzer().configurationHash).toBe(analyzer.configurationHash);
  });
  it('maps a failing Gradle run to one tool-error finding', () => {
    const root = temporaryRoot('nitpicker-java-unit-');
    writeFiles(root, { GRADLE_FAIL: 'tool crashed\n' });

    const { findings } = analyzeJavaSnapshot(root, { ...fakeGradleRun });

    expect(findings).toEqual([
      {
        tool: 'java',
        rule: 'gradle-failure',
        path: '.',
        identity: 'gradle-failure',
        message: `Java preset failed on your change: tool crashed. ${linkSentence('gradleFails')}`,
        classification: 'tool-error',
      },
    ]);
  });
  it.each([
    ['java', false],
    ['kotlin', true],
  ])('accepts maven and gradle module-build-failed tool errors in the %s report', (_, kotlin) => {
    const analyzer = createJavaAnalyzer({ kotlin });
    const repoRoot = path.resolve('/repo');
    const mavenFindings = failedModuleFindings(
      [
        {
          module: {
            coordinates: 'demo:ui:1.0',
            packaging: 'jar',
            basedir: path.join(repoRoot, 'ui'),
            buildDirectory: path.join(repoRoot, 'ui', 'target'),
          },
          reason:
            'Failed to execute goal org.apache.maven.plugins:maven-enforcer-plugin:3.5.0:enforce on project ui: failed',
        },
      ],
      repoRoot,
    );
    const gradleFindings = skippedModuleFindings(
      [{ path: ':docs:processor', dir: 'docs/processor' }],
      {
        tasks: [{ project: ':docs:processor', task: 'nitpickerPmd', reason: 'PMD crashed' }],
        error: new Error('failed'),
      },
    );
    const findings = [...mavenFindings, ...gradleFindings];

    const report = reportFromAnalyzerOutput(
      { ...analyzer, acceptedExitCodes: [0] },
      { status: 0, signal: null, stdoutText: JSON.stringify({ findings }), stderrText: '' },
    );

    expect(report.findings).toEqual(findings);
  });
});

describe('Java analyzer errors that are not build failures', () => {
  const sources = {
    'build.gradle': "plugins { id 'java' }\n",
    'src/main/java/demo/A.java': 'package demo;\n\npublic final class A {}\n',
  };

  it('keeps a test console line that the length limit cuts at a space', () => {
    const root = temporaryRoot('nitpicker-java-console-');
    const line = `2024-05-01T12:00:01.123Z  WARN 4242 --- [main] demo.A : late ${'bean '.repeat(80)}`;
    writeFiles(root, {
      ...sources,
      'test-results/test/TEST-demo.ATest.xml': `<testsuite name="demo.ATest"><testcase classname="demo.ATest" name="works"><system-err>${line}</system-err></testcase></testsuite>`,
    });

    const { findings } = analyzeJavaSnapshot(root, { ...fakeGradleRun });

    expect(labelsOf(findings, 'tool', 'rule').map((label) => label.replace(' ', '/'))).toEqual([
      'test-runtime/test-console-output',
    ]);
    expect(listOf(fieldOf(findings[0], 'tokens')).at(-1)).toBe('bean');
  });

  it('reports an error in its own code as an internal error, not a Gradle failure', () => {
    const root = temporaryRoot('nitpicker-java-internal-');
    writeFiles(root, { ...sources, 'checkstyle-report.xml': '<nope/>' });

    const { findings } = analyzeJavaSnapshot(root, { ...fakeGradleRun });

    expect(findings).toEqual([
      {
        tool: 'java',
        rule: INTERNAL_ERROR_RULE,
        path: '.',
        identity: INTERNAL_ERROR_RULE,
        message: `Internal error in the java analyzer: Checkstyle report root element must be <checkstyle>. ${linkSentence('analyzerCrashed')}`,
        classification: 'tool-error',
      },
    ]);
  });
});

describe('Gradle failure diagnostics', () => {
  it.each([
    { stderr: 'short failure', stdout: '', expected: 'short failure' },
    { stderr: '', stdout: 'stdout failure', expected: 'stdout failure' },
    { stderr: '', stdout: '', expected: 'no diagnostic output' },
  ])(
    'keeps the short diagnostic or empty-output fallback: $expected',
    ({ stderr, stdout, expected }) => {
      const root = temporaryRoot('nitpicker-gradle-diagnostic-');
      const logRoot = path.join(temporaryRoot('nitpicker-gradle-logs-'), 'logs');
      writeFiles(root, { GRADLE_FAIL: stderr, GRADLE_STDOUT: stdout });

      const { findings } = analyzeJavaSnapshot(root, {
        ...fakeGradleRun,
        policy: { logRoot, logLabel: 'logs' },
      });

      expect(fieldOf(findings[0], 'message')).toBe(
        `Java preset failed on your change: ${expected}\nFull Gradle log: logs/java-head-gradle.log\n` +
          linkSentence('gradleFails'),
      );
      expect(readFileSync(path.join(logRoot, 'java-head-gradle.log'), 'utf8')).toBe(
        `=== stdout ===\n${stdout}\n=== stderr ===\n${stderr}\n`,
      );
    },
  );
  it('keeps the log line of a message that only the long log path makes overlong', () => {
    const root = temporaryRoot('nitpicker-gradle-long-');
    const logRoot = path.join(temporaryRoot('nitpicker-gradle-logs-'), 'logs');
    const lines = Array.from({ length: 20 }, (_, index) => `${String(index)}${'x'.repeat(400)}`);
    writeFiles(root, { GRADLE_FAIL: lines.join('\n') });
    const logLabel = 'l'.repeat(600);

    const message = textOf(
      fieldOf(
        analyzeJavaSnapshot(root, { ...fakeGradleRun, policy: { logRoot, logLabel } }).findings[0],
        'message',
      ),
    );

    expect(message.split('\n').slice(-2)).toEqual([
      `Full Gradle log: ${logLabel}/java-head-gradle.log`,
      linkSentence('gradleFails'),
    ]);
    expect(message.length).toBeGreaterThan(4000);
    expect(message).not.toContain('...');
  });

  it('keeps the cause and saves the full output under the report folder on both sides', async () => {
    const failure = [
      'warning: ordinary compiler noise\n'.repeat(300),
      'FAILURE: Build failed with an exception.',
      '* What went wrong:',
      "Execution failed for task ':test'.",
      '> There were failing tests. See the report at: build/reports/tests/test/index.html',
      '* Try:',
      '> Run with --stacktrace option to get the stack trace.',
    ].join('\n');
    const root = kotlinRepository({ GRADLE_FAIL: failure, GRADLE_STDOUT: 'full stdout marker' });
    writeFiles(root, { 'change.txt': 'head change' });
    commit(root, 'change');

    const gradleLogs = () =>
      readdirSync(tmpdir()).filter((name) => name.startsWith('nitpicker-gradle-failure-'));
    const before = gradleLogs();

    const result = await run(root);
    const errors = listOf(result.json('tool-errors.json'));
    const snapshotOf = (error: unknown) => textOf(fieldOf(error, 'snapshot'));

    expect(gradleLogs()).toEqual(before);
    expect(result.exitCode).toBe(2);
    expect(errors.map(snapshotOf).sort()).toEqual(['base', 'head']);
    const where: Readonly<Record<string, string>> = { base: 'on the base', head: 'on your change' };
    expect(errors.map((error) => fieldOf(error, 'message'))).toEqual(
      errors
        .map(snapshotOf)
        .map((snapshot) =>
          [
            `Kotlin preset failed ${where[snapshot] ?? ''}: Execution failed for task ':test'.`,
            '> There were failing tests. See the report at: build/reports/tests/test/index.html',
            `Full Gradle log: ${result.reports}/logs/kotlin-${snapshot}-gradle.log`,
            linkSentence('gradleFails'),
          ].join('\n'),
        ),
    );
    expect(
      errors
        .map(snapshotOf)
        .map((snapshot) =>
          readFileSync(path.join(result.reports, 'logs', `kotlin-${snapshot}-gradle.log`), 'utf8'),
        ),
    ).toEqual(errors.map(() => `=== stdout ===\nfull stdout marker\n=== stderr ===\n${failure}\n`));
  });
});
