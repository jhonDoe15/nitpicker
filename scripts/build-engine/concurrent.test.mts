import { spawn, type ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { prepareEngine } from './build-engine.mts';
import { useEngineWorktrees } from './test-support/engine-worktrees.mts';

const engineWorktrees = useEngineWorktrees('concurrent-engine-');
const moduleUrl = pathToFileURL(path.join(import.meta.dirname, 'build-engine.mts')).href;
const lockUrl = pathToFileURL(
  path.join(import.meta.dirname, '../../core/tooling/file-lock.mts'),
).href;
const NAME = process.platform === 'win32' ? 'nitpicker-engine.exe' : 'nitpicker-engine';
const COMPILER = 'rustc test\nhost: test-host\n';
const PROCESS_TIMEOUT_MS = 20_000;
const script = `
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { prepareEngine } from ${JSON.stringify(moduleUrl)};
import { withWaitedLock } from ${JSON.stringify(lockUrl)};
const root = process.argv[1];
process.stdout.write('requesting\\n');
prepareEngine(root, {
  lock: (file, settings, operation) => {
    process.stdout.write('locking\\n');
    return withWaitedLock(file, settings, operation);
  },
  mode: 'build',
  environment: {},
  compiler: () => ${JSON.stringify(COMPILER)},
  compile: ({ targetDirectory }) => {
    appendFileSync(path.join(root, 'compiled'), 'compiled\\n');
    process.stdout.write('building\\n');
    readFileSync(0, 'utf8');
    const release = path.join(targetDirectory, 'test-host', 'release');
    mkdirSync(release, { recursive: true });
    writeFileSync(path.join(release, ${JSON.stringify(NAME)}), 'engine');
  },
});
process.stdout.write('ready\\n');
`;

function request(root: string) {
  const child = spawn(process.execPath, ['--input-type=module', '-e', script, root], {
    timeout: PROCESS_TIMEOUT_MS,
  });
  const lines = createInterface(child.stdout)[Symbol.asyncIterator]();
  let errors = '';
  child.stderr.on('data', (chunk: Buffer) => {
    errors += chunk.toString();
  });
  async function nextLine(): Promise<unknown> {
    const line = await lines.next();
    return line.done === true ? `ended: ${errors}` : line.value;
  }
  return { child, exited: exitCodeOf(child), nextLine };
}

async function exitCodeOf(child: ChildProcess): Promise<unknown> {
  const exit: unknown[] = await once(child, 'exit');
  return exit[0];
}

async function buildTwice(root: string, other: string) {
  const first = request(root);
  try {
    const started = [await first.nextLine(), await first.nextLine(), await first.nextLine()];
    const second = request(other);
    try {
      const waiting = [await second.nextLine(), await second.nextLine()];
      first.child.stdin.end('finish');
      second.child.stdin.end('finish');
      const lines = [...started, ...waiting, await first.nextLine(), await second.nextLine()];
      return { lines, exits: [await first.exited, await second.exited] };
    } finally {
      second.child.kill();
    }
  } finally {
    first.child.kill();
  }
}

describe('concurrent worktree engine builds', () => {
  let folders: { readonly root: string; readonly other: string };
  let outcome: Awaited<ReturnType<typeof buildTwice>>;

  beforeAll(async () => {
    folders = engineWorktrees({
      '.github/actions/engine/action.yml':
        "runs:\n  steps:\n    - env:\n        SOURCES: hashFiles('engine/src/**')\n",
      'engine/src/main.rs': 'source',
    });
    outcome = await buildTwice(folders.root, folders.other);
  });

  it('lets one process compile while another waits for the same cached binary', () => {
    const { root, other } = folders;
    expect(outcome).toEqual({
      lines: ['requesting', 'locking', 'building', 'requesting', 'locking', 'ready', 'ready'],
      exits: [0, 0],
    });
    expect(readFileSync(path.join(root, 'compiled'), 'utf8')).toBe('compiled\n');
    expect(existsSync(path.join(other, 'compiled'))).toBe(false);
    const options = { mode: 'restore', environment: {}, compiler: () => COMPILER } as const;
    expect(prepareEngine(other, options)).toBe(path.join(other, 'engine/target/release', NAME));
  });
});
