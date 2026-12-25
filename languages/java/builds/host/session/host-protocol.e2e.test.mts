import { Worker } from 'node:worker_threads';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { javaCommand } from '../../../maven/maven-command.mts';
import { hostedToolSpawn } from '../client/host-tools.mts';
import { TRACE_VARIABLE } from '../config/host-environment.config.mts';
import { READY, BUSY, hostPid, isHostProcess, hostFile } from '../config/host-files.mts';
import { startProbeHost, type ProbeHost } from './test-support/probe-host.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
// Resolving the pinned tools can download from Maven Central, so the host starts in a hook:
// `vitest list` (the e2e shard-plan check) imports this file and must not touch the network.
const START_TIMEOUT_MS = 300_000;
const WAIT_MS = 30_000;
const IDLE_MS = 8000;
const HOSTS_AFTER_TOOLS = 4;
const EXPECTED_ERROR =
  '<sources>/B.java:1: Fehler: Symbol nicht gefunden\nclass B { A a; int y = "text"; }\n          ^\n  Symbol: Klasse A\n  Ort: Klasse B\n<sources>/B.java:1: Fehler: Inkompatible Typen: String kann nicht in int konvertiert werden\nclass B { A a; int y = "text"; }\n                       ^\n2 Fehler\n';
const EXPECTED_EDGES =
  '<output> -> java.base\n   A                                                  -> java.lang.Object                                   java.base\n';

let probe: ProbeHost | undefined;

beforeAll(() => {
  probe = enabled ? startProbeHost(process.env['NITPICKER_MAVEN']) : undefined;
}, START_TIMEOUT_MS);

afterAll(() => {
  probe?.dispose();
});

function host() {
  if (probe === undefined) {
    throw new Error('the probe host is only available when NITPICKER_JAVA_E2E=1');
  }
  return probe;
}

function hostKeys(): string[] {
  return readdirSync(path.join(host().work, 'hosts'))
    .filter((name) => name.endsWith(READY))
    .map((name) => name.slice(0, -READY.length));
}

function lines(text: string | undefined): string[] {
  return (text ?? '').split('\n');
}

describe.skipIf(!enabled)('a shared tool JVM', () => {
  it('starts, and answers with the output and exit status of a separate JVM', () => {
    const first = host().run(['echo']);
    const second = host().run(['echo']);

    expect([first?.status, first?.stdout, first?.stderr]).toEqual([0, 'out 1\n', 'err 1\n']);
    expect([second?.status, second?.stdout]).toEqual([0, 'out 2\n']);
  });

  it.each([
    [['exit', '3'], 3],
    [['runtime-exit'], 4],
    [['throw'], 1],
  ])('reports exit status for %j without stopping the host', (args, status) => {
    const result = host().run(args);

    expect([result?.status, host().run(['echo'])?.status]).toEqual([status, 0]);
  });

  it('skips code after System.exit the way a real exit does, apart from finally blocks', () => {
    expect(host().run(['exit', '2'])?.stdout).toBe('finally ran\n');
  });

  it('prints an uncaught exception to stderr', () => {
    expect(lines(host().run(['throw'])?.stderr)[0]).toBe(
      'Exception in thread "main" java.lang.IllegalStateException: boom',
    );
  });

  it('runs the shutdown hooks of the job when it ends', () => {
    expect(host().run(['hook'])?.stdout).toBe('hook ran\n');
  });

  it('sends what a logging framework writes to the error stream to the job that is running', () => {
    const second = lines(host().run(['jul'])?.stderr);
    const third = lines(host().run(['jul'])?.stderr);

    expect(second[1]).toMatch(/^WARNING: jul warning \d+$/u);
    expect(third).toHaveLength(3);
    expect(third[1]).toMatch(/^WARNING: jul warning \d+$/u);
    expect(third[1]).not.toBe(second[1]);
  });

  it('ends the job at once with the status of an exit from another thread', () => {
    expect([host().run(['thread-exit'])?.status, host().run(['echo'])?.status]).toEqual([7, 0]);
  });

  it('does not run shutdown hooks after a halt from another thread', () => {
    const result = host().run(['thread-halt']);

    expect([result?.status, result?.stdout, host().run(['echo'])?.status]).toEqual([9, '', 0]);
  });

  it('gives the threads of the common pool the loader of the tool', () => {
    expect(host().run(['pool'])?.stdout).toBe('true\n');
  });

  it('lets a loader that the tool opens without a parent find the classes of the tool', () => {
    expect(host().run(['own-loader'])?.stdout).toBe('true\n');
  });

  it('gives the tool the working directory and starts a separate host for other JVM flags', () => {
    const flagged = host().run(['properties'], undefined, ['-Dprobe.flag=on']);
    const plain = host().run(['properties']);

    expect([flagged?.stdout, plain?.stdout]).toEqual([
      `${host().work} on\n`,
      `${host().work} null\n`,
    ]);
    expect(hostKeys()).toHaveLength(2);
  });

  it('answers a job that is too long as a timed out process, then starts a fresh host', () => {
    const slow = host().run(['sleep', '60000'], 1500);

    expect([slow?.status, Reflect.get(slow?.error ?? {}, 'code')]).toEqual([null, 'ETIMEDOUT']);
    expect(host().run(['echo'])?.stdout).toBe('out 1\n');
  });
});

function collections(): number {
  return Number(host().run(['collections'])?.stdout);
}

describe.skipIf(!enabled)('the heap of a shared tool JVM', () => {
  it('is not collected between two jobs, and is once the host stays idle', async () => {
    const before = collections();
    const between = collections();

    expect(between).toBe(before);
    await expect.poll(collections, { interval: IDLE_MS, timeout: 3 * IDLE_MS }).toBe(before + 1);
  });

  it('is collected right after a job that left it large', () => {
    const before = collections();
    host().run(['fill', '600']);

    expect(collections()).toBe(before + 1);
  });
});

describe.skipIf(!enabled)('a shared tool JVM that runs a long job', () => {
  beforeAll(() => {
    const worker = new Worker(new URL('./test-support/busy-worker.mts', import.meta.url), {
      workerData: {
        java: javaCommand('java'),
        classpath: [host().classes],
        args: ['sleep', '4000'],
        cwd: host().work,
      },
    });
    worker.unref();
  });

  it('leaves a job to a plain spawn while the host is busy', async () => {
    const directory = path.join(host().work, 'hosts');
    await vi.waitFor(
      () => {
        expect(readdirSync(directory).filter((name) => name.endsWith(BUSY))).toHaveLength(1);
      },
      { timeout: WAIT_MS },
    );

    expect(host().run(['echo'])).toBeUndefined();
    await vi.waitFor(
      () => {
        expect(host().run(['echo'])?.status).toBe(0);
      },
      { timeout: WAIT_MS },
    );
  });
});

function waitingCallers(calls: number, trace: string): Promise<unknown[]> {
  return Promise.all(
    ['a', 'b'].map((name) => {
      const sources = host().temporary(`nitpicker-wait-src-${name}-`);
      const output = host().temporary(`nitpicker-wait-out-${name}-`);
      const worker = new Worker(new URL('./test-support/javac-worker.mts', import.meta.url), {
        env: { ...process.env, [TRACE_VARIABLE]: trace },
        workerData: { javac: javaCommand('javac'), cwd: host().work, sources, output, calls },
      });
      return new Promise<unknown>((resolve, reject) => {
        worker.once('message', resolve);
        worker.once('error', reject);
      });
    }),
  );
}

describe.skipIf(!enabled)('two callers that make javac calls at once', () => {
  const calls = 6;
  const outcome: { trace: string; statuses: readonly unknown[] } = { trace: '', statuses: [] };

  beforeAll(async () => {
    outcome.trace = path.join(host().temporary('nitpicker-tool-trace-'), 'trace.txt');
    outcome.statuses = await waitingCallers(calls, outcome.trace);
  }, WAIT_MS);

  it('make each call wait for the busy host instead of starting a JVM of its own', () => {
    expect(outcome.statuses).toEqual([Array(calls).fill(0), Array(calls).fill(0)]);
    expect(readFileSync(outcome.trace, 'utf8').split('\n').filter(Boolean)).toEqual(
      Array(calls * 2).fill('hosted javac'),
    );
  });
});

describe.skipIf(!enabled)('the shared tool JVMs of a run', () => {
  it('runs javac and jdeps in the host with the output, status and language of the commands', () => {
    const sources = host().temporary('nitpicker-tool-src-');
    const output = host().temporary('nitpicker-tool-out-');
    const report = path.join(output, 'jdeps.txt');
    writeFileSync(path.join(sources, 'A.java'), 'class A { int x = 1; }\n');
    writeFileSync(path.join(sources, 'B.java'), 'class B { A a; int y = "text"; }\n');
    const options = { cwd: host().work, encoding: 'utf8' as const };
    const good = hostedToolSpawn(
      javaCommand('javac'),
      ['-J-Duser.language=en', '-J-Duser.country=US', '-d', output, path.join(sources, 'A.java')],
      options,
    );
    const bad = hostedToolSpawn(
      javaCommand('javac'),
      ['-J-Duser.language=de', '-d', output, '-Xlint:all', path.join(sources, 'B.java')],
      options,
    );
    const edges = hostedToolSpawn(javaCommand('jdeps'), ['-verbose:class', output], {
      ...options,
      stdoutFile: report,
    });

    expect([good.status, good.stderr, bad.status, edges.status]).toEqual([0, '', 1, 0]);
    expect(bad.stderr.replaceAll(sources, '<sources>')).toBe(EXPECTED_ERROR);
    expect(readFileSync(report, 'utf8').replaceAll(path.basename(output), '<output>')).toBe(
      EXPECTED_EDGES,
    );
  });

  it('stops every host when the run ends', async () => {
    const directory = path.join(host().work, 'hosts');
    const keys = hostKeys();
    const pids = keys.map((key) => hostPid(directory, key));
    host().stopHosts();

    expect(keys).toHaveLength(HOSTS_AFTER_TOOLS);
    expect(keys.map((key) => existsSync(hostFile(directory, key, READY)))).toEqual(
      keys.map(() => false),
    );
    await vi.waitFor(
      () => {
        expect(pids.map((pid) => isHostProcess(pid))).toEqual(pids.map(() => false));
      },
      { timeout: WAIT_MS },
    );
  });
});
