import { closeSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { Readable } from 'node:stream';
import { afterAll, afterEach, describe, expect, it } from 'vitest';
import { serveRequests } from './hosted-requests.mts';

type Served = {
  readonly statuses: string;
  readonly hostStderr: string;
};

const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-hosted-requests-'));
const savedDirectory = process.cwd();
const savedEnvironment = { ...process.env };

function script(name: string, source: string): string {
  const file = path.join(directory, name);
  writeFileSync(file, source);
  return file;
}

function restoreEnvironment(): void {
  for (const name of Object.keys(process.env)) {
    Reflect.deleteProperty(process.env, name);
  }
  Object.assign(process.env, savedEnvironment);
}

const echoRunner = script(
  'echo-runner.mjs',
  `export async function hostedRun(args, output, environment) {
  process.stdout.write('text ');
  await new Promise((resolve) => process.stdout.write(Buffer.from('bytes\\n'), resolve));
  process.stderr.write('note\\n');
  output.stdout.write(\`\${environment.PROBE ?? 'unset'} \${environment.COUNT ?? 'dropped'}\\n\`);
  output.stdout.write(\`\${process.cwd()}\\n\`);
  return Number(args[0]);
}
`,
);

const stringThrower = script(
  'string-thrower.mjs',
  "export async function hostedRun() { throw 'plain failure'; }",
);

const stacklessThrower = script(
  'stackless-thrower.mjs',
  `export async function hostedRun() {
  const error = new Error('no stack');
  error.stack = undefined;
  throw error;
}
`,
);

const plainScript = script('plain.mjs', 'export const value = 1;');

function requestLine(runner: string, args: readonly string[], name: string): string {
  return JSON.stringify({
    script: runner,
    args,
    cwd: directory,
    env: { PATH: process.env['PATH'], PROBE: 'set', COUNT: 3 },
    stdoutFile: path.join(directory, `${name}.out`),
    stderrFile: path.join(directory, `${name}.err`),
  });
}

function outputOf(name: string): string {
  return readFileSync(path.join(directory, name), 'utf8');
}

async function serve(
  lines: readonly string[],
  retireResidentBytes?: number,
  reportResident = false,
): Promise<Served> {
  const statusFile = path.join(directory, 'status');
  const stderrFile = path.join(directory, 'host-stderr');
  const status = openSync(statusFile, 'w');
  const stderr = openSync(stderrFile, 'w');
  try {
    await serveRequests(Readable.from(lines.map((line) => `${line}\n`)), {
      process,
      statusDescriptor: status,
      stderrDescriptor: stderr,
      ...(retireResidentBytes === undefined ? {} : { retireResidentBytes }),
      reportResident,
    });
  } finally {
    closeSync(status);
    closeSync(stderr);
  }
  return { statuses: outputOf('status'), hostStderr: outputOf('host-stderr') };
}

afterEach(() => {
  process.chdir(savedDirectory);
  restoreEnvironment();
});

afterAll(() => {
  rmSync(directory, { recursive: true, force: true });
});

describe('analyzer host requests', () => {
  it('runs each request with its own output, directory and environment', async () => {
    const served = await serve([
      requestLine(echoRunner, ['0'], 'first'),
      '   ',
      requestLine(echoRunner, ['4'], 'second'),
    ]);

    expect(served).toEqual({ statuses: '{"status":0}\n{"status":4}\n', hostStderr: '' });
    expect(outputOf('first.out')).toBe(`text bytes\nset dropped\n${directory}\n`);
    expect(outputOf('first.err')).toBe('note\n');
    expect(outputOf('second.out')).toBe(`text bytes\nset dropped\n${directory}\n`);
  });

  it.each([
    [stringThrower, 'string', 'plain failure\n'],
    [stacklessThrower, 'stackless', 'no stack\n'],
  ])('reports what %s threw in the task error output', async (runner, name, text) => {
    const served = await serve([requestLine(runner, [], name)]);

    expect(served).toEqual({ statuses: '{"status":1}\n', hostStderr: '' });
    expect(outputOf(`${name}.err`)).toBe(text);
  });

  it('reports a script without a hosted entry point', async () => {
    const served = await serve([requestLine(plainScript, [], 'plain')]);

    expect(served.statuses).toBe('{"status":1}\n');
    expect(outputOf('plain.err')).toMatch(
      /^TypeError: \S+plain\.mjs does not export hostedRun\n[\s\S]*$/u,
    );
  });

  it('reports a request whose output files cannot open on the host error output', async () => {
    const missing = path.join(directory, 'missing', 'task');
    const line = JSON.stringify({
      script: echoRunner,
      args: ['0'],
      cwd: directory,
      env: {},
      stdoutFile: missing,
      stderrFile: `${missing}.err`,
    });

    const served = await serve([line]);

    expect(served.statuses).toBe('{"status":1}\n');
    expect(served.hostStderr).toMatch(
      /^Error: ENOENT: no such file or directory, open '\S+task'\n[\s\S]*$/u,
    );
  });

  it('answers its task, asks to retire and stops serving once it holds too much memory', async () => {
    const served = await serve(
      [requestLine(echoRunner, ['0'], 'large'), requestLine(echoRunner, ['0'], 'never')],
      1,
    );

    expect(served).toEqual({ statuses: '{"status":0,"retire":true}\n', hostStderr: '' });
    expect(outputOf('large.out')).toBe(`text bytes\nset dropped\n${directory}\n`);
  });

  it('adds its resident size to each status line when asked to', async () => {
    const served = await serve(
      [requestLine(echoRunner, ['0'], 'sized'), requestLine(echoRunner, ['0'], 'unserved')],
      1,
      true,
    );

    expect(served.statuses).toMatch(/^\{"status":0,"megabytes":[1-9]\d*,"retire":true\}\n$/u);
  });
});
