import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { shellWith } from './fixture.mts';

const MEASURE = fileURLToPath(new URL('./measure.mts', import.meta.url));
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-measure-test-'));
const commands = path.join(root, 'bin');

mkdirSync(commands);
for (const [name, script] of [
  [
    'npx',
    `echo "$*" >> '${path.join(root, 'npx.log')}'\ncase "$6" in coverage) exit 2 ;; crap) exit 1 ;; esac\n`,
  ],
  ['npm', 'exit 0\n'],
] as const) {
  writeFileSync(path.join(commands, name), `#!/bin/sh\n${script}`);
  chmodSync(path.join(commands, name), 0o755);
}

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

function isolatedGit(): NodeJS.ProcessEnv {
  const inherited = Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_'));
  return { ...Object.fromEntries(inherited), GIT_CONFIG_GLOBAL: '/dev/null' };
}

async function measure(args: readonly string[]) {
  const written: string[] = [];
  const logged: string[] = [];
  vi.stubGlobal('process', {
    ...process,
    argv: ['node', MEASURE, ...args],
    env: { ...isolatedGit(), PATH: `${commands}${path.delimiter}${String(process.env['PATH'])}` },
    stdout: { write: (text: string) => written.push(text) },
    stderr: { write: (text: string) => logged.push(text) },
  });
  vi.resetModules();
  await import('./measure.mts');
  const report: unknown = JSON.parse(written.join(''));
  return { report, logged };
}

function repository(): string {
  const project = mkdtempSync(path.join(root, 'project-'));
  shellWith(isolatedGit()).checked(project, 'git', ['init', '-b', 'main']);
  return project;
}

function temporaryFolder(): string {
  const folder = mkdtempSync(path.join(root, 'tmp-'));
  vi.stubEnv('TMPDIR', folder);
  return folder;
}

describe('measuring the analyzers of a project', () => {
  it('times each analyzer three times and leaves a failed one and its dependants out', async () => {
    const json = path.join(root, 'report.json');
    const temporary = temporaryFolder();

    const { report, logged } = await measure(['--project', repository(), '--json', json, '--x']);

    expect(report).toHaveProperty('runs', 3);
    expect(report).toHaveProperty('failed', ['coverage']);
    expect(report).not.toHaveProperty('weights.coverage');
    expect(report).not.toHaveProperty('weights.crap');
    expect(report).toHaveProperty('weights.eslint-lint');
    expect(logged.filter((line) => line === 'coverage: exit 2\n')).toHaveLength(3);
    expect(JSON.parse(readFileSync(json, 'utf8'))).toEqual(report);
    expect(readdirSync(temporary)).toEqual([]);
  });

  it('compares with the base it is given', async () => {
    rmSync(path.join(root, 'npx.log'), { force: true });

    await measure(['--project', repository(), '--runs', '1', '--base', 'release']);

    expect(readFileSync(path.join(root, 'npx.log'), 'utf8').split('\n')[0]).toMatch(
      /^--no-install nitpicker --base release --analyzer \S+ --output \S+$/u,
    );
  });

  it('removes the temporary project it built', async () => {
    const temporary = temporaryFolder();

    const { report } = await measure(['--fixture', 'consumer', '--runs', '1']);

    expect(report).toHaveProperty('fixture', 'consumer');
    expect(readdirSync(temporary)).toEqual([]);
  });

  it('keeps the project it is told to keep', async () => {
    const kept = path.join(root, 'kept');

    await measure(['--fixture', 'consumer', '--runs', '1', '--keep', kept]);

    expect(existsSync(path.join(kept, 'package.json'))).toBe(true);
  });

  it('needs a project or a known fixture', async () => {
    await expect(measure(['--fixture', 'other'])).rejects.toThrow('Pass --project <dir>');
  });

  it('refuses a project that is not a git root', async () => {
    await expect(measure(['--project', commands, '--base', 'main'])).rejects.toThrow(
      'is not a git root',
    );
  });
});
