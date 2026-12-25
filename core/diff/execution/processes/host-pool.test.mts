import { ChildProcess, spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { signalChildProcess, stopActiveChildren, trackChild, untrackChild } from './children.mts';
import { openedIfPresent, type RunningTask, startHostedTask } from './host-pool.mts';
import { endIdleHosts, endJob, keepIdleHosts, startJob } from './idle-hosts.mts';

type Outcome = {
  readonly status: unknown;
  readonly signal: unknown;
  readonly stdout: string;
  readonly stderr: string;
};

const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-host-pool-'));

function script(name: string, source: string): string {
  const file = path.join(directory, name);
  writeFileSync(file, source);
  return file;
}

const echoRunner = script(
  'echo-runner.mjs',
  `export async function hostedRun(args, output, environment) {
  console.log(\`log \${args.join(' ')}\`);
  output.stdout.write(\`\${process.pid} \${environment.PROBE ?? 'unset'} \${process.cwd()}\\n\`);
  output.stderr.write(\`warn \${args[0]}\\n\`);
  return Number(args[1] ?? 0);
}
`,
);

const otherRunner = script('other-runner.mjs', "export { hostedRun } from './echo-runner.mjs';\n");

const unlinkRunner = script(
  'unlink-runner.mjs',
  `import { unlinkSync } from 'node:fs';
export async function hostedRun([file]) {
  unlinkSync(file);
  return 0;
}
`,
);

const exitRunner = script(
  'exit-runner.mjs',
  'export async function hostedRun() { process.exit(7); }',
);

const plainScript = script('plain.mjs', 'export const value = 1;');

const hostStderrRunner = script(
  'host-stderr-runner.mjs',
  `import { writeSync } from 'node:fs';
export async function hostedRun() {
  let left = 3 * 600 * 1024;
  while (left > 0) {
    try {
      left -= writeSync(2, 'x'.repeat(Math.min(left, 64 * 1024)));
    } catch {}
  }
  process.exit(9);
}
`,
);

const garbledStatusRunner = script(
  'garbled-status-runner.mjs',
  `import { writeSync } from 'node:fs';
export async function hostedRun() {
  writeSync(3, 'not a status\\n');
  return 0;
}
`,
);

const retiringRunner = script(
  'retiring-runner.mjs',
  `import { writeSync } from 'node:fs';
export async function hostedRun(args, output) {
  output.stdout.write(\`\${process.pid}\`);
  writeSync(3, '{"status":0,"retire":true}\\n');
  return 0;
}
`,
);

const sleepRunner = script(
  'sleep-runner.mjs',
  'export async function hostedRun() { await new Promise(() => setInterval(() => {}, 1000)); }',
);

async function outcomeOf(run: RunningTask, stdoutFile: string): Promise<Outcome> {
  const chunks: Buffer[] = [];
  run.stderr?.on('data', (chunk) => {
    chunks.push(chunk);
  });
  const closed: unknown[] = await once(run.events, 'close');
  return {
    status: closed[0],
    signal: closed[1],
    stdout: readFileSync(stdoutFile, 'utf8'),
    stderr: Buffer.concat(chunks).toString('utf8'),
  };
}

function emptyStdoutFile(): string {
  const file = path.join(directory, `stdout-${randomUUID()}`);
  writeFileSync(file, '');
  return file;
}

async function runHosted(
  args: readonly string[],
  env: NodeJS.ProcessEnv = { PATH: process.env['PATH'] },
): Promise<Outcome> {
  const stdoutFile = emptyStdoutFile();
  const run = startHostedTask({ command: process.execPath, args, cwd: directory, env }, stdoutFile);
  return await outcomeOf(run, stdoutFile);
}

afterAll(() => {
  rmSync(directory, { recursive: true, force: true });
});

const signalOf: (text: string) => NodeJS.Signals = JSON.parse;

async function startedChild(script: string): Promise<ChildProcess> {
  const child = spawn('sh', ['-c', script], {
    detached: true,
    stdio: ['ignore', 'pipe', 'ignore'],
  });
  await once(child.stdout, 'data');
  return child;
}

describe('analyzer child processes', () => {
  it('leaves a child that never started alone', () => {
    expect(signalChildProcess(new ChildProcess(), 'SIGTERM')).toBeUndefined();
  });

  it('reports a signal that neither the process group nor the child accepts', async () => {
    const child = await startedChild('echo ready; exec sleep 30');
    const failure = signalChildProcess(child, signalOf('"SIGBOGUS"'));
    child.kill('SIGKILL');
    await once(child, 'exit');

    expect(failure?.kind).toBe('signal-failed');
    expect(failure?.error).toBeInstanceOf(TypeError);
  });

  it('stops tracked children with SIGTERM and kills those that stay', async () => {
    const child = await startedChild('trap "" TERM; echo ready; exec sleep 30');
    trackChild(child);
    const exited = once(child, 'exit');
    try {
      stopActiveChildren({ forceKillDelayMs: 50 });
      const closed: unknown[] = await exited;

      expect(closed).toEqual([null, 'SIGKILL']);
    } finally {
      untrackChild(child);
    }
  });
});

describe('opening a host output file', () => {
  it('reports a file that does not exist as absent', () => {
    expect(openedIfPresent(path.join(tmpdir(), randomUUID()))).toBeUndefined();
  });

  it('rethrows an open error other than a missing file', () => {
    const denied = Object.assign(new Error('denied'), { code: 'EACCES' });

    expect(() =>
      openedIfPresent('/denied', () => {
        throw denied;
      }),
    ).toThrow(denied);
  });
});

describe('analyzer host pool', () => {
  it('runs consecutive tasks in one host with their own output and environment', async () => {
    const first = await runHosted([echoRunner, 'one', '0'], {
      PATH: process.env['PATH'],
      PROBE: 'set',
    });
    const second = await runHosted([echoRunner, 'two', '3']);

    expect(first.status).toBe(0);
    expect(second.status).toBe(3);
    const [firstLog, firstProbe] = first.stdout.split('\n');
    const [secondLog, secondProbe] = second.stdout.split('\n');
    expect([firstLog, secondLog]).toEqual(['log one 0', 'log two 3']);
    expect(firstProbe?.split(' ').slice(1)).toEqual(['set', directory]);
    expect(secondProbe?.split(' ').slice(1)).toEqual(['unset', directory]);
    expect(secondProbe?.split(' ')[0]).toBe(firstProbe?.split(' ')[0]);
    expect(first.stderr).toBe('warn one\n');
    expect(second.stderr).toBe('warn two\n');
  });

  it('reports no error output when the task removed the file it goes to', async () => {
    const stdoutFile = emptyStdoutFile();
    const args = [unlinkRunner, `${stdoutFile}.stderr`];
    const env = { PATH: process.env['PATH'] };
    const run = startHostedTask(
      { command: process.execPath, args, cwd: directory, env },
      stdoutFile,
    );

    await expect(outcomeOf(run, stdoutFile)).resolves.toEqual({
      status: 0,
      signal: undefined,
      stdout: '',
      stderr: '',
    });
  });

  it('starts a fresh host after a task fails', async () => {
    const failed = await runHosted([echoRunner, 'bad', '2']);
    const next = await runHosted([echoRunner, 'next', '0']);

    expect(failed.status).toBe(2);
    expect(next.status).toBe(0);
    const pidOf = (outcome: Outcome): string | undefined =>
      outcome.stdout.split('\n')[1]?.split(' ')[0];
    expect(pidOf(next)).toMatch(/^\d+$/u);
    expect(pidOf(next)).not.toBe(pidOf(failed));
  });

  it('reports a script without a hosted entry point as a failed task', async () => {
    const outcome = await runHosted([plainScript]);

    expect(outcome.status).toBe(1);
    expect(outcome.stderr).toMatch(
      /^TypeError: \S+plain\.mjs does not export hostedRun\n[\s\S]*$/u,
    );
  });

  it('settles the running task when the host exits', async () => {
    const outcome = await runHosted([exitRunner]);

    expect(outcome).toEqual({ status: 7, signal: undefined, stdout: '', stderr: '' });
  });

  it('settles the running task with the signal that stopped the host', async () => {
    const stdoutFile = emptyStdoutFile();
    const run = startHostedTask(
      {
        command: process.execPath,
        args: [sleepRunner],
        cwd: directory,
        env: { PATH: process.env['PATH'] },
      },
      stdoutFile,
    );
    setTimeout(() => run.signal('SIGTERM'), 200);

    expect(await outcomeOf(run, stdoutFile)).toEqual({
      status: undefined,
      signal: 'SIGTERM',
      stdout: '',
      stderr: '',
    });
  });

  it('runs a task without a working directory in the current one', async () => {
    const stdoutFile = emptyStdoutFile();
    const run = startHostedTask(
      {
        command: process.execPath,
        args: [exitRunner],
        env: { PATH: process.env['PATH'], NODE_OPTIONS: '--no-warnings' },
      },
      stdoutFile,
    );

    expect(await outcomeOf(run, stdoutFile)).toEqual({
      status: 7,
      signal: undefined,
      stdout: '',
      stderr: '',
    });
  });

  it('keeps only the first mebibyte of what the host writes to its error output', async () => {
    const outcome = await runHosted([hostStderrRunner]);
    const mebibyte = 1024 * 1024;

    expect(outcome.status).toBe(9);
    expect(/^x+$/u.test(outcome.stderr)).toBe(true);
    expect(outcome.stderr.length).toBeGreaterThanOrEqual(mebibyte);
    expect(outcome.stderr.length).toBeLessThan(3 * 600 * 1024);
  });

  it('settles a task whose host reports an unreadable status without a status', async () => {
    const outcome = await runHosted([garbledStatusRunner]);

    expect(outcome).toEqual({ status: undefined, signal: undefined, stdout: '', stderr: '' });
  });

  it('starts a fresh host after a host asks to retire', async () => {
    const retired = await runHosted([retiringRunner]);
    const next = await runHosted([retiringRunner]);

    expect([retired.status, next.status]).toEqual([0, 0]);
    expect(next.stdout).toMatch(/^\d+$/u);
    expect(next.stdout).not.toBe(retired.stdout);
  });

  it('gives a host that serves any folder tasks of other folders', async () => {
    const other = mkdtempSync(path.join(tmpdir(), 'nitpicker-host-pool-other-'));
    try {
      const outcomes = [];
      for (const cwd of [directory, other]) {
        const stdoutFile = emptyStdoutFile();
        const run = startHostedTask(
          {
            command: process.execPath,
            args: [echoRunner, 'any', '0'],
            cwd,
            env: { PATH: process.env['PATH'] },
          },
          stdoutFile,
          { folders: 'any' },
        );
        outcomes.push(await outcomeOf(run, stdoutFile));
      }
      const [first, second] = outcomes.map((outcome) => outcome.stdout.split('\n')[1]?.split(' '));
      expect(second?.[0]).toBe(first?.[0]);
      expect([first?.[2], second?.[2]]).toEqual([directory, realpathSync(other)]);
    } finally {
      rmSync(other, { recursive: true, force: true });
    }
  });
});

describe('analyzer hosts of a project worker', () => {
  it('keeps an idle host past its idle exit while a job runs, for the next task', async () => {
    keepIdleHosts({ maxIdle: 2, lingerMs: 5_000, memory: undefined });
    startJob();
    try {
      vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
      const first = await runHosted([echoRunner, 'first', '0']);
      vi.advanceTimersByTime(60_000);
      vi.useRealTimers();
      const second = await runHosted([echoRunner, 'second', '0']);
      const pidOf = (outcome: Outcome): string | undefined =>
        outcome.stdout.split('\n')[1]?.split(' ')[0];

      expect(pidOf(first)).toMatch(/^\d+$/u);
      expect(pidOf(second)).toBe(pidOf(first));
    } finally {
      vi.useRealTimers();
      endIdleHosts();
      keepIdleHosts(undefined);
      endJob();
    }
  });

  it('gives each kind of check to the host that has done it before', async () => {
    const works = [
      [echoRunner, 'check', '0', '--kind', 'format'],
      [echoRunner, 'check', '0', '--kind', 'types'],
      [echoRunner, 'check', '0'],
      [otherRunner, 'check', '0'],
    ];
    const { before, after } = await inOneJob(async () => {
      const first = await Promise.all(works.map((work) => hostOf(work)));
      const later: (string | undefined)[] = [];
      for (const work of works) {
        later.push(await hostOf(work), await hostOf(work));
      }
      return { before: first, after: later };
    });

    expect(new Set(before).size).toBe(4);
    expect(after).toEqual(before.flatMap((pid) => [pid, pid]));
  });

  it('gives work that a host refused to run to another idle host next', async () => {
    const [refusing, other, next] = await inOneJob(async () => {
      const both = await Promise.all([
        hostOf([echoRunner, 'graph', '0']),
        hostOf([otherRunner, 'graph', '0']),
      ]);
      const refused = await hostOf([echoRunner, 'graph', '75']);
      expect(refused).toBe(both[0]);
      return [...both, await hostOf([echoRunner, 'graph', '0'])];
    });

    expect(refusing).not.toBe(other);
    expect(next).toBe(other);
  });
});

async function hostOf(args: readonly string[]): Promise<string | undefined> {
  return (await runHosted(args)).stdout.split('\n')[1]?.split(' ')[0];
}

async function inOneJob<Result>(job: () => Promise<Result>): Promise<Result> {
  keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory: undefined });
  startJob();
  try {
    return await job();
  } finally {
    endIdleHosts();
    keepIdleHosts(undefined);
    endJob();
  }
}
