import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT as INIT_SCRIPT_UNTYPED } from '../../../catalog/java-build.mts';
import { reportsUnder } from '../../../builds/host/session/test-support/report-parity.mts';
import { collectJavaFindings } from '../../java-diff.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../../test-support/gradle-e2e.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';

// The tool tasks of one project hand their work to Gradle workers, so they run at once. One Gradle worker
// runs them one after another, as before: the reports and findings of concurrent runs must match that
// serial run, also when repeated (a race shows as a difference between repeats).
const INIT_SCRIPT: string = INIT_SCRIPT_UNTYPED;
const RUNS_TIMEOUT_MS = 300_000;
const PROBE_TIMEOUT_MS = 180_000;
const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const fixture = path.resolve(import.meta.dirname, '../../fixtures/guards-project');
const CONCURRENT_RUNS = 3;
const SERIAL = 'org.gradle.workers.max=1\n';
const CONCURRENT = 'org.gradle.workers.max=4\n';
const DUPLICATE_REPORTS =
  /(?:^|\/)(?:jscpd(?:-renamed)?\/|(?:renamed-)?(?:kotlin-)?duplicates\.json$)/u;
// A work item that waits for the project's next task, and one that fails: both through the same
// hand-off the tool tasks use.
const PROBE_TASKS = `
def overlap = file('build/overlap.txt')
def waiting = file('build/waiting')
def marker = file('build/next-task-started')
tasks.register('waitForNextTask') { task ->
    doLast {
        waiting.parentFile.mkdirs()
        waiting.text = 'waiting'
        gradle.ext.nitpickerToolHost.inWorker(task) {
            def deadline = System.currentTimeMillis() + 60_000
            while (!marker.exists() && System.currentTimeMillis() < deadline) {
                Thread.sleep(100)
            }
            overlap.text = marker.exists() ? 'overlapped' : 'timed out'
        }
    }
}
tasks.register('nextTask') {
    doLast {
        if (waiting.exists()) {
            marker.parentFile.mkdirs()
            marker.text = 'started'
        }
    }
}
tasks.register('failingWork') { task ->
    doLast {
        gradle.ext.nitpickerToolHost.inWorker(task) { throw new GradleException('failingWork failed on purpose') }
    }
}
`;
const SPOTBUGS_RUN_END = /The following classes needed for analysis were missing/gu;
const TOOL_TASKS = ['nitpickerErrorProne', 'nitpickerLint', 'nitpickerSpotbugs'];
const TOOL_REPORTS = ['errorprone.json', 'javac-lint.txt', 'spotbugs.sarif'];
// The tool tasks that hand their work to a worker. The Checkstyle engine tasks have none left when the engine
// families task ran their engine pass.
const WORKER_TASKS = [
  'nitpickerErrorProneEngine',
  'nitpickerErrorProne',
  'nitpickerLint',
  'nitpickerSpotbugs',
  'nitpickerPmd',
  'nitpickerJdeps',
  'nitpickerForbiddenApis',
  'nitpickerStructure',
  'nitpickerSpringArch',
  'nitpickerFormat',
  'nitpickerCpd',
];
// A task that runs right after a tool task has started, and notes whether the tool task's work was still
// running: a task of the same project can only start meanwhile when the tool task handed its work to a worker.
const HAND_OFF_TASKS = `
def started = java.util.concurrent.ConcurrentHashMap.newKeySet()
${JSON.stringify(WORKER_TASKS).replaceAll('"', "'")}.each { name ->
    tasks.matching { it.name == name }.configureEach { doFirst { started << name } }
    tasks.register("handOff_\${name}") {
        mustRunAfter { tasks.getByName(name).taskDependencies.getDependencies(tasks.getByName(name)) }
        doLast {
            def tool = tasks.getByName(name)
            def note = file("build/hand-off/\${name}.txt")
            note.parentFile.mkdirs()
            note.text = !started.contains(name) ? 'not started' : (tool.state.executed ? 'finished' : 'on a worker')
        }
    }
}
`;
// Records when Gradle resolves Error Prone's own jars, and keeps SpotBugs' jars out of every repository,
// so that resolving them fails.
const TOOL_JARS = `
dependencies.components.withModule('com.google.errorprone:error_prone_core') {
    file('build/resolved-error-prone.txt').with { parentFile.mkdirs(); text = 'resolved' }
}
repositories.configureEach { content { excludeModule('com.github.spotbugs', 'spotbugs') } }
`;
// Stands in for nitpicker's engine step of Error Prone and SpotBugs: it answers every check and pattern,
// leaves them all to the tools, or fails once the SpotBugs run beside it is running (seen in the process
// list by its report path). The other rule writers run as usual.
const FAKE_ENGINE = `
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
const [mode, kind, planFile] = process.argv.slice(2);
const plan = JSON.parse(readFileSync(planFile, 'utf8'));
if (kind === 'errorprone-engine' && mode === 'answers') {
  for (const file of plan.argumentFiles) {
    const lines = readFileSync(file, 'utf8').split('\\n');
    writeFileSync(file, lines.slice(0, lines.indexOf('--sources') + 1).join('\\n') + '\\n');
  }
}
if (kind === 'spotbugs-engine') {
  if (mode === 'answers') {
    writeFileSync(path.join(plan.reportDir, 'spotbugs.sarif'), '{"version":"2.1.0","runs":[]}');
  } else {
    writeFileSync(path.join(plan.reportDir, 'spotbugs-engine-arguments.txt'), '');
    process.stdout.write('beside\\n');
  }
  const deadline = Date.now() + 60_000;
  const besideRunning = () =>
    execFileSync('ps', ['-ww', '-eo', 'args'], { encoding: 'utf8' })
      .split('\\n')
      .some((line) => line.includes('FindBugs2') && line.includes(plan.reportDir));
  while (mode === 'fails' && Date.now() < deadline && !besideRunning()) {
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}
`;
const temporary: string[] = [];

type Run = { readonly reports: Record<string, string>; readonly findings: unknown };

function projectWith(properties: string, extra = ''): string {
  const root = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-tool-workers-')), 'guards');
  temporary.push(path.dirname(root));
  cpSync(fixture, root, { recursive: true });
  writeFileSync(path.join(root, 'gradle.properties'), properties);
  if (extra !== '') {
    writeFileSync(
      path.join(root, 'build.gradle'),
      readFileSync(path.join(root, 'build.gradle'), 'utf8') + extra,
    );
  }
  return root;
}

// SpotBugs names source roots by a hash of their path, so every run analyzes the same copy.
function analyze(root: string, properties: string): Run {
  writeFileSync(path.join(root, 'gradle.properties'), properties);
  const reportDirectory = path.join(root, 'reports');
  try {
    const findings = collectJavaFindings(root, {
      gradle,
      policy: { quick: true },
      reportDirectory,
    });
    const reports = Object.fromEntries(
      Object.entries(reportsUnder(reportDirectory, root)).filter(
        ([name]) => !DUPLICATE_REPORTS.test(name),
      ),
    );
    return { reports, findings };
  } finally {
    rmSync(reportDirectory, { recursive: true, force: true });
  }
}

function runGradle(
  root: string,
  tasks: readonly string[],
  environment: Readonly<Record<string, string>> = {},
): SpawnSyncReturns<string> {
  return spawnSync(
    gradle,
    ['--console=plain', '--continue', '--no-configuration-cache', '-I', INIT_SCRIPT, ...tasks],
    {
      cwd: root,
      encoding: 'utf8',
      timeout: GRADLE_STEP_TIMEOUT_MS,
      env: { ...process.env, ...environment },
    },
  );
}

// The node command nitpicker's Gradle tasks start, with the Error Prone and SpotBugs engine steps faked.
// The fake catches the engine helpers by their command line, so a build that uses it turns the Node call
// servers off: a call they serve runs inside a server process, not a node process of its own.
function fakeEngineNode(root: string, mode: 'answers' | 'leaves' | 'fails'): string {
  const script = path.join(root, 'fake-engine.mjs');
  const node = path.join(root, `fake-node-${mode}.sh`);
  writeFileSync(script, FAKE_ENGINE);
  writeFileSync(
    node,
    [
      '#!/bin/sh',
      'case "$2" in',
      `  errorprone-engine|spotbugs-engine) exec "${process.execPath}" "${script}" ${mode} "$2" "$3" ;;`,
      `  *) exec "${process.execPath}" "$@" ;;`,
      'esac',
      '',
    ].join('\n'),
  );
  chmodSync(node, 0o755);
  return node;
}

// The rule ids of a SpotBugs SARIF report, sorted, or the file's state when it is not one.
function spotbugsRules(file: string): string[] {
  const text = readOptional(file);
  if (text === undefined) {
    return ['no report'];
  }
  const run = listOf(fieldOf(parseJson(text), 'runs'))[0];
  return fieldOf(fieldOf(fieldOf(run, 'tool'), 'driver'), 'name') === 'SpotBugs'
    ? listOf(fieldOf(run, 'results'))
        .map((result) => textOf(fieldOf(result, 'ruleId')))
        .sort()
    : ['not a SpotBugs report'];
}

function readOptional(file: string): string | undefined {
  return existsSync(file) ? readFileSync(file, 'utf8') : undefined;
}

function failedTasks(output: string): string[] {
  return [...output.matchAll(/Execution failed for task '([^']+)'/gu)].map(
    ([, task]) => task ?? '',
  );
}

afterAll(() => {
  for (const directory of temporary.splice(0)) {
    rmSync(directory, { recursive: true, force: true });
  }
});

describe.skipIf(!enabled)('the tool tasks of one Gradle project on Gradle workers', () => {
  let serial: Run;
  let concurrent: Run[];

  beforeAll(() => {
    const root = projectWith(SERIAL);
    // The first run also compiles helper programs into the Gradle user home and leaves their arguments
    // files beside the reports; later runs find them compiled.
    analyze(root, SERIAL);
    serial = analyze(root, SERIAL);
    concurrent = Array.from({ length: CONCURRENT_RUNS }, () => analyze(root, CONCURRENT));
  }, RUNS_TIMEOUT_MS);

  it('write the reports and findings of the serial run, in every repeated concurrent run', () => {
    const names = Object.keys(serial.reports);
    expect(TOOL_REPORTS.filter((name) => !names.some((key) => key.endsWith(`/${name}`)))).toEqual(
      [],
    );
    expect(concurrent.map(({ reports }) => reports)).toEqual(concurrent.map(() => serial.reports));
    expect(concurrent.map(({ findings }) => findings)).toEqual(
      concurrent.map(() => serial.findings),
    );
  });

  it(
    'run a work item while the next task of the project runs, and fail only the task whose work failed',
    () => {
      const root = projectWith(CONCURRENT, PROBE_TASKS);
      const result = runGradle(root, ['waitForNextTask', 'nextTask', 'failingWork', ...TOOL_TASKS]);
      const output = result.stdout + result.stderr;
      const reports = path.join(root, 'build/nitpicker');

      expect(result.status, output).not.toBe(0);
      expect(failedTasks(output)).toEqual([':failingWork']);
      expect(readFileSync(path.join(root, 'build/overlap.txt'), 'utf8')).toBe('overlapped');
      expect(TOOL_REPORTS.filter((name) => !existsSync(path.join(reports, name)))).toEqual([]);
    },
    PROBE_TIMEOUT_MS,
  );

  it(
    'hand the work of every converted tool task to a worker, so the next task starts meanwhile',
    () => {
      const root = projectWith('org.gradle.workers.max=16\n', HAND_OFF_TASKS);
      const tasks = WORKER_TASKS.flatMap((name) => [name, `handOff_${name}`]);
      const result = runGradle(root, tasks, { NITPICKER_ENGINE: 'off' });
      const output = result.stdout + result.stderr;

      expect(result.status, output).toBe(0);
      expect(
        Object.fromEntries(
          WORKER_TASKS.map((name) => [
            name,
            readOptional(path.join(root, 'build/hand-off', `${name}.txt`)),
          ]),
        ),
      ).toEqual(Object.fromEntries(WORKER_TASKS.map((name) => [name, 'on a worker'])));
    },
    PROBE_TIMEOUT_MS,
  );

  it(
    'resolve Error Prone and SpotBugs jars only for the work the engine leaves to them',
    () => {
      const reports = (root: string) => path.join(root, 'build/nitpicker');
      const answered = projectWith(CONCURRENT, TOOL_JARS);
      const answeredRun = runGradle(answered, [
        `-Pnitpicker.node=${fakeEngineNode(answered, 'answers')}`,
        '-Pnitpicker.nodeCalls=false',
        'nitpickerErrorProne',
        'nitpickerSpotbugs',
      ]);
      const left = projectWith(CONCURRENT, TOOL_JARS);
      const leftRun = runGradle(left, [
        `-Pnitpicker.node=${fakeEngineNode(left, 'leaves')}`,
        '-Pnitpicker.nodeCalls=false',
        'nitpickerErrorProne',
        'nitpickerSpotbugs',
      ]);
      const answeredOutput = answeredRun.stdout + answeredRun.stderr;
      const leftOutput = leftRun.stdout + leftRun.stderr;

      expect(answeredRun.status, answeredOutput).toBe(0);
      expect([
        readOptional(path.join(answered, 'build/resolved-error-prone.txt')),
        readOptional(path.join(reports(answered), 'errorprone.json')),
        readOptional(path.join(reports(answered), 'spotbugs.sarif')),
      ]).toEqual([undefined, '[]\n', '{"version":"2.1.0","runs":[]}']);
      expect(failedTasks(leftOutput), leftOutput).toEqual([':nitpickerSpotbugs']);
      expect(leftOutput).toMatch(/^\s*> Could not find com\.github\.spotbugs:spotbugs:[\d.]+\.$/mu);
      expect(readOptional(path.join(left, 'build/resolved-error-prone.txt'))).toBe('resolved');
      expect(existsSync(path.join(reports(left), 'errorprone.json'))).toBe(true);
    },
    PROBE_TIMEOUT_MS,
  );

  it(
    "follow the build's own hooks on a Checkstyle task in its engine step",
    () => {
      const engine = 'nitpickerCheckstyleMainEngine';
      const outcome = (output: string) =>
        output.match(new RegExp(`^> Task :${engine}(?: [A-Z-]+)?$`, 'mu'))?.[0] ?? 'not run';
      const report = (root: string) =>
        readOptional(path.join(root, 'build/nitpicker/checkstyle.xml'))?.replaceAll(root, '<root>');
      const excluded = projectWith(CONCURRENT);
      const excludedRun = runGradle(excluded, ['checkstyleMain', '-x', 'checkstyleMain']);
      const off = projectWith(CONCURRENT, 'tasks.named("checkstyleMain") { enabled = false }\n');
      const offRun = runGradle(off, ['checkstyleMain']);
      const skipped = projectWith(CONCURRENT, `tasks.named("${engine}") { onlyIf { false } }\n`);
      const skippedRun = runGradle(skipped, ['checkstyleMain']);
      const usual = projectWith(CONCURRENT);
      const usualRun = runGradle(usual, ['checkstyleMain']);

      expect(
        [excludedRun, offRun, skippedRun, usualRun].map((run) => [run.status, outcome(run.stdout)]),
      ).toEqual([
        [0, 'not run'],
        [0, `> Task :${engine} SKIPPED`],
        [0, `> Task :${engine} SKIPPED`],
        [0, `> Task :${engine}`],
      ]);
      expect(report(excluded)).toBeUndefined();
      expect(report(off)).toBeUndefined();
      expect(report(skipped)).toBe(report(usual));
      expect(report(usual)).toMatch(/<checkstyle /u);
    },
    PROBE_TIMEOUT_MS,
  );

  it(
    "stop the first SpotBugs run once the engine has failed and keep only the full run's report",
    () => {
      const root = projectWith(CONCURRENT);
      const report = path.join(root, 'build/nitpicker/spotbugs.sarif');
      const alone = runGradle(root, ['nitpickerSpotbugs'], { NITPICKER_ENGINE: 'off' });
      const aloneRules = spotbugsRules(report);
      // The fake engine leaves every pattern to SpotBugs and, once the first SpotBugs run is running, ends
      // without its report: it failed.
      const failed = runGradle(root, [
        '--info',
        `-Pnitpicker.node=${fakeEngineNode(root, 'fails')}`,
        '-Pnitpicker.nodeCalls=false',
        'nitpickerSpotbugs',
      ]);
      const output = failed.stdout + failed.stderr;

      expect([alone.status, failed.status], output).toEqual([0, 0]);
      expect(
        output.match(/nitpicker stopped the first SpotBugs run: the engine failed/gu),
      ).toHaveLength(1);
      // SpotBugs lists the classes it missed when its analysis ends: only the full run gets there.
      expect(output.match(SPOTBUGS_RUN_END)).toHaveLength(1);
      expect(spotbugsRules(report)).toEqual(aloneRules);
    },
    PROBE_TIMEOUT_MS,
  );
});
