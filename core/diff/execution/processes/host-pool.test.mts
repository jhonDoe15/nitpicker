import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { type RunningTask, startHostedTask } from './host-pool.mts';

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

const exitRunner = script(
  'exit-runner.mjs',
  'export async function hostedRun() { process.exit(7); }',
);

const plainScript = script('plain.mjs', 'export const value = 1;');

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
  return outcomeOf(run, stdoutFile);
}

afterAll(() => {
  rmSync(directory, { recursive: true, force: true });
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
});
