import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it, onTestFinished, vi } from 'vitest';
import { FORCE_KILL_DELAY_MS, executeAnalyzerTask } from './process.mts';
import {
  type AnalyzerReport,
  reportFromAnalyzerOutput,
  withUnchecked,
} from './report/analyzer-report.mts';
import { task, waitForFile } from './test-support/analyzer-task.mts';
import { fileURLToPath } from 'node:url';
import { fieldOf } from '../../../shared/values/readers.mts';

const schedulerUrl = new URL('./scheduler/run-scheduler.mts', import.meta.url).href;
const STOP_WAIT_MS = 4000;
const STOP_POLL_MS = 50;

const SCHEDULER_SCRIPT = [
  `import { runScheduler } from ${JSON.stringify(schedulerUrl)};`,
  "let input = '';",
  'for await (const chunk of process.stdin) input += chunk;',
  'await runScheduler(JSON.parse(input).tasks, undefined);',
  '',
].join('\n');

function wrapperReport(reportedTools: readonly string[], finding: object): AnalyzerReport {
  return reportFromAnalyzerOutput(
    { ...task('wrapper'), reportedTools },
    {
      status: 0,
      signal: null,
      stdoutText: JSON.stringify({ findings: [finding] }),
      stderrText: '',
    },
  );
}

const PROBE_FINDING =
  "{tool:'probe',rule:'r',path:'a',identity:'i',message:String(process.pid),classification:'enforceable'}";

function isRunning(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

function launchedPid(report: AnalyzerReport): number {
  return Number(report.findings.map((finding) => fieldOf(finding, 'message'))[0]);
}

describe('analyzer process execution', () => {
  it('runs a light hosted analyzer in the analyzer host', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'analyzer-hosted-'));
    const runner = path.join(root, 'runner.mjs');
    writeFileSync(
      runner,
      `export async function hostedRun(args, output) { output.stdout.write(JSON.stringify({findings:[${PROBE_FINDING}]})); return 0; }`,
    );
    const base = task('probe');
    try {
      const report = await executeAnalyzerTask({
        ...base,
        timeoutMs: 30_000,
        invocation: { command: process.execPath, args: [runner], cwd: root, launch: 'hosted' },
      });

      expect(launchedPid(report)).not.toBe(process.pid);
      expect(report.findings).toHaveLength(1);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
  it('adds a tool error for each file the engine crashed on while the analyzer ran', async () => {
    const script = [
      "const { appendFileSync } = require('node:fs');",
      "const crash = { pass: 'rust-reuse', file: '/snapshot/src/a.rs', reason: 'x' };",
      "appendFileSync(process.env.NITPICKER_ENGINE_CRASHES, JSON.stringify(crash) + '\\n');",
      'process.stdout.write(JSON.stringify({ findings: [] }));',
    ].join('\n');
    const base = task('probe');

    const report = await executeAnalyzerTask({
      ...base,
      timeoutMs: 30_000,
      projectRoot: '/snapshot',
      invocation: { ...base.invocation, args: ['--eval', script] },
    });

    expect(
      report.findings.map((found) => [fieldOf(found, 'rule'), fieldOf(found, 'path')]),
    ).toEqual([['rule-crashed', 'src/a.rs']]);
  });
  it('names a crashed file from the folder of the run when the task has no project root', async () => {
    const file = path.join(process.cwd(), 'src/a.rs');
    const script = [
      "const { appendFileSync } = require('node:fs');",
      `const crash = { pass: 'rust-reuse', file: ${JSON.stringify(file)}, reason: 'x' };`,
      "appendFileSync(process.env.NITPICKER_ENGINE_CRASHES, JSON.stringify(crash) + '\\n');",
      'process.stdout.write(JSON.stringify({ findings: [] }));',
    ].join('\n');
    const base = task('probe');

    const report = await executeAnalyzerTask({
      ...base,
      timeoutMs: 30_000,
      invocation: { command: base.invocation.command, args: ['--eval', script] },
    });

    expect(report.findings.map((found) => fieldOf(found, 'path'))).toEqual(['src/a.rs']);
  });
  it('spawns a hosted analyzer that needs more memory than the host offers', async () => {
    const base = task('probe');
    const report = await executeAnalyzerTask({
      ...base,
      timeoutMs: 30_000,
      memoryMegabytes: 700,
      invocation: {
        ...base.invocation,
        args: ['-e', `process.stdout.write(JSON.stringify({findings:[${PROBE_FINDING}]}))`],
        launch: 'hosted',
      },
    });

    expect(report.findings).toHaveLength(1);
  });
  it('hosts an analyzer whose own process fits the host, though the processes it starts need more', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'analyzer-hosted-'));
    const runner = path.join(root, 'runner.mjs');
    writeFileSync(
      runner,
      `export async function hostedRun(args, output) { output.stdout.write(JSON.stringify({findings:[${PROBE_FINDING}]})); return 0; }`,
    );
    try {
      const report = await executeAnalyzerTask({
        ...task('probe'),
        timeoutMs: 30_000,
        memoryMegabytes: 2150,
        ownProcessMegabytes: 400,
        invocation: { command: process.execPath, args: [runner], cwd: root, launch: 'hosted' },
      });

      expect(launchedPid(report)).not.toBe(process.pid);
      expect(report.findings).toHaveLength(1);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
  it('names an unknown signal for an analyzer that ended without a status', () => {
    expect(() =>
      reportFromAnalyzerOutput(task('gone'), {
        status: null,
        signal: null,
        stdoutText: '',
        stderrText: '',
      }),
    ).toThrow('gone crashed with signal unknown: no diagnostic output');
  });
  it('fails an analyzer that ended before its oversized output was noticed', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const base = task('huge');
    const script = `require('node:fs').ftruncateSync(1, ${String(2 ** 40)})`;

    await expect(
      executeAnalyzerTask({
        ...base,
        timeoutMs: 30_000,
        invocation: { ...base.invocation, args: ['-e', script] },
      }),
    ).rejects.toThrow('huge exceeded the analyzer output limit');
  });
  it('accepts findings of declared wrapped tools and rejects any other tool', () => {
    const finding = {
      tool: 'inner',
      rule: 'r',
      path: 'a',
      identity: 'i',
      message: 'm',
      classification: 'enforceable',
    };

    expect(wrapperReport(['inner'], finding)).toEqual({ findings: [finding] });
    expect(() => wrapperReport([], finding)).toThrow(
      'wrapper emitted a finding for unexpected tool inner',
    );
  });
  it.each([
    [true, '60000'],
    [false, 'unset'],
  ])('passes a configured deadline (%s) to the analyzer process', async (configured, seen) => {
    const probe = {
      ...task('probe'),
      timeoutMs: 60_000,
      configuredTimeout: configured,
      invocation: {
        command: process.execPath,
        args: [
          '-e',
          "process.stdout.write(JSON.stringify({findings:[{tool:'probe',rule:'r',path:'a',identity:'i',message:process.env.NITPICKER_ANALYZER_TIMEOUT_MS ?? 'unset',classification:'enforceable'}]}))",
        ],
        cwd: fileURLToPath(new URL('../', import.meta.url)),
        env: { PATH: process.env['PATH'] },
      },
    };

    const report = await executeAnalyzerTask(probe);

    expect(report.findings.map((finding) => fieldOf(finding, 'message'))).toEqual([seen]);
  });
  it.each([
    [240_000, '240000'],
    [0, 'unset'],
  ])('passes the size allowance of the deadline (%s) to the analyzer process', async (ms, seen) => {
    const probe = {
      ...task('probe'),
      sizeAllowanceMs: ms,
      invocation: {
        command: process.execPath,
        args: [
          '-e',
          "process.stdout.write(JSON.stringify({findings:[{tool:'probe',rule:'r',path:'a',identity:'i',message:process.env.NITPICKER_ANALYZER_SIZE_ALLOWANCE_MS ?? 'unset',classification:'enforceable'}]}))",
        ],
        cwd: fileURLToPath(new URL('../', import.meta.url)),
        env: { PATH: process.env['PATH'] },
      },
    };

    const report = await executeAnalyzerTask(probe);

    expect(report.findings.map((finding) => fieldOf(finding, 'message'))).toEqual([seen]);
  });
  it('hides the CI job summary path from analyzers and keeps the rest of the environment', async () => {
    const probe = {
      ...task('probe'),
      invocation: {
        command: process.execPath,
        args: [
          '-e',
          `process.stdout.write(JSON.stringify({findings:[{tool:'probe',rule:'r',path:'a',identity:'i',message:\`\${process.env.GITHUB_STEP_SUMMARY ?? 'unset'} \${process.env.KEPT}\`,classification:'enforceable'}]}))`,
        ],
        cwd: fileURLToPath(new URL('../', import.meta.url)),
        env: { ...process.env, GITHUB_STEP_SUMMARY: '/tmp/summary.md', KEPT: 'kept' },
      },
    };

    await expect(executeAnalyzerTask(probe)).resolves.toEqual({
      findings: [
        {
          tool: 'probe',
          rule: 'r',
          path: 'a',
          identity: 'i',
          message: 'unset kept',
          classification: 'enforceable',
        },
      ],
    });
  });
  it('stops an analyzer that keeps writing to stdout past the output limit', async () => {
    const base = task('runaway');
    const runaway = {
      ...base,
      timeoutMs: 60_000,
      invocation: {
        ...base.invocation,
        args: [
          '-e',
          "const chunk = Buffer.alloc(1024 * 1024, 120); for (;;) require('node:fs').writeSync(1, chunk);",
        ],
      },
    };

    await expect(executeAnalyzerTask(runaway)).rejects.toThrow(
      'runaway exceeded the analyzer output limit',
    );
  });
  it('force-kills an analyzer that ignores timeout termination', async () => {
    const fixtureRoot = mkdtempSync(path.join(tmpdir(), 'analyzer-scheduler-force-kill-'));
    const readyMarker = path.join(fixtureRoot, 'ready');
    const stuck = task('stuck');
    const analyzerTask = {
      ...stuck,
      timeoutMs: 500,
      invocation: {
        ...stuck.invocation,
        args: [
          '--input-type=module',
          '-e',
          `import { writeFileSync } from 'node:fs'; process.on('SIGTERM', () => {}); writeFileSync(${JSON.stringify(readyMarker)}, ''); setInterval(() => {}, 1_000);`,
        ],
      },
    };

    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      const outcome = executeAnalyzerTask(analyzerTask);
      await waitForFile(readyMarker);
      vi.advanceTimersByTime(500);
      vi.advanceTimersByTime(FORCE_KILL_DELAY_MS);
      await expect(outcome).rejects.toThrow('stuck timed out after 500 ms');
    } finally {
      vi.useRealTimers();
      rmSync(fixtureRoot, { recursive: true, force: true });
    }
  });
  it.each(['SIGINT', 'SIGTERM'] as const)(
    'does not start queued analyzers after %s',
    async (shutdownSignal) => {
      const fixtureRoot = mkdtempSync(path.join(tmpdir(), 'analyzer-scheduler-cancellation-'));
      const activeMarker = path.join(fixtureRoot, 'active');
      const partialMarker = path.join(fixtureRoot, 'active.partial');
      const queuedMarker = path.join(fixtureRoot, 'queued');
      const scheduler = spawn(process.execPath, ['--input-type=module', '-e', SCHEDULER_SCRIPT], {
        stdio: ['pipe', 'pipe', 'pipe'],
      });
      const tasks = [
        {
          ...task('active'),
          timeoutMs: 60_000,
          invocation: {
            command: process.execPath,
            args: [
              '--input-type=module',
              '-e',
              `import { renameSync, writeFileSync } from 'node:fs'; writeFileSync(${JSON.stringify(partialMarker)}, String(process.pid)); renameSync(${JSON.stringify(partialMarker)}, ${JSON.stringify(activeMarker)}); setInterval(() => {}, 1_000);`,
            ],
            cwd: fixtureRoot,
          },
        },
        {
          ...task('queued'),
          timeoutMs: 60_000,
          invocation: {
            command: process.execPath,
            args: [
              '--input-type=module',
              '-e',
              `import { writeFileSync } from 'node:fs'; writeFileSync(${JSON.stringify(queuedMarker)}, ''); process.stdout.write('{"findings":[]}');`,
            ],
            cwd: fixtureRoot,
          },
        },
      ];

      try {
        scheduler.stdin.end(JSON.stringify({ tasks }));
        await waitForFile(activeMarker);
        scheduler.kill(shutdownSignal);
        const closed: unknown[] = await once(scheduler, 'close');
        const [status, signal] = closed;

        expect(status === null ? signal : status).not.toBe(0);
        expect(existsSync(queuedMarker)).toBe(false);
        const activePid = Number(readFileSync(activeMarker, 'utf8'));
        await vi.waitFor(
          () => {
            expect(isRunning(activePid)).toBe(false);
          },
          { timeout: STOP_WAIT_MS, interval: STOP_POLL_MS },
        );
      } finally {
        if (scheduler.exitCode === null && scheduler.signalCode === null) {
          scheduler.kill('SIGKILL');
        }
        rmSync(fixtureRoot, { recursive: true, force: true });
      }
    },
  );
});

describe('what an analyzer could not check', () => {
  const note = (message: string) => ({ tool: 'demo', message });
  const finding = {
    tool: 'demo',
    rule: 'demo-rule',
    path: 'a.ts',
    identity: 'a.ts:1',
    message: 'found',
    classification: 'violation',
  } as const;

  it('adds findings and run notes to those of the report', () => {
    const report = { findings: [finding], runNotes: [note('first')] };
    expect(withUnchecked(report, { findings: [finding], runNotes: [note('second')] })).toEqual({
      findings: [finding, finding],
      runNotes: [note('first'), note('second')],
    });
  });

  it('adds only what there is', () => {
    const report = { findings: [] };
    expect(withUnchecked(report, { findings: [], runNotes: [] })).toBe(report);
    expect(withUnchecked(report, { findings: [finding], runNotes: [] })).toEqual({
      findings: [finding],
    });
    expect(withUnchecked(report, { findings: [], runNotes: [note('only')] })).toEqual({
      findings: [],
      runNotes: [note('only')],
    });
  });
});

describe('an engine step that fails outside a notice scope in an analyzer', () => {
  const scope = new URL('../../../shared/engine/notices/notice-scope.mts', import.meta.url).href;
  const step = { step: 'demo-step', tool: 'structure', label: 'demo', unchecked: 'The checks' };
  const source = [
    `const { noteEngineFailure } = await import(${JSON.stringify(scope)});`,
    'export async function hostedRun(args, output) {',
    `  noteEngineFailure(${JSON.stringify(step)}, 'the engine failed: x');`,
    '  output.stdout.write(JSON.stringify({ findings: [] }));',
    '  return 0;',
    '}',
    "if (process.argv[2] === 'own') await hostedRun([], process);",
    '',
  ].join('\n');

  it.each(['own', 'hosted'] as const)('is a tool error of its %s process', async (launch) => {
    const root = mkdtempSync(path.join(tmpdir(), 'analyzer-notice-'));
    const runner = path.join(root, 'runner.mjs');
    writeFileSync(runner, source);
    onTestFinished(() => {
      rmSync(root, { recursive: true, force: true });
    });

    const report = await executeAnalyzerTask({
      ...task('probe'),
      timeoutMs: 30_000,
      invocation: {
        command: process.execPath,
        args: launch === 'own' ? [runner, 'own'] : [runner],
        cwd: root,
        ...(launch === 'hosted' ? { launch } : {}),
      },
    });

    expect(
      report.findings.map((found) => [fieldOf(found, 'tool'), fieldOf(found, 'rule')]),
    ).toEqual([['structure', 'engine-unavailable']]);
  });
});
