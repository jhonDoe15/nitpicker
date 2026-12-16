import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT as INIT_SCRIPT_UNTYPED } from '../../../catalog/java-build.mts';
import { reportsUnder } from '../../../builds/host/session/test-support/report-parity.mts';
import { collectJavaFindings } from '../../java-diff.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../../test-support/gradle-e2e.mts';

// Error Prone, the javac lint and SpotBugs hand their work to Gradle workers, so the tool tasks of one
// project run at once. One Gradle worker runs them one after another, as before: the reports and
// findings of concurrent runs must match that serial run, also when repeated (a race shows as a
// difference between repeats).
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
const TOOL_TASKS = ['nitpickerErrorProne', 'nitpickerLint', 'nitpickerSpotbugs'];
const TOOL_REPORTS = ['errorprone.json', 'javac-lint.txt', 'spotbugs.sarif'];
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

function runGradle(root: string, tasks: readonly string[]): SpawnSyncReturns<string> {
  return spawnSync(
    gradle,
    ['--console=plain', '--continue', '--no-configuration-cache', '-I', INIT_SCRIPT, ...tasks],
    { cwd: root, encoding: 'utf8', timeout: GRADLE_STEP_TIMEOUT_MS },
  );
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
});
