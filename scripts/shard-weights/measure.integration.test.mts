import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
  ['npx', 'case "$6" in crap) exit 2 ;; coverage) exit 1 ;; esac\n'],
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
});

async function measure(args: readonly string[]) {
  const written: string[] = [];
  const logged: string[] = [];
  vi.stubGlobal('process', {
    ...process,
    argv: ['node', MEASURE, ...args],
    env: { ...process.env, PATH: `${commands}${path.delimiter}${String(process.env['PATH'])}` },
    stdout: { write: (text: string) => written.push(text) },
    stderr: { write: (text: string) => logged.push(text) },
  });
  vi.resetModules();
  await import('./measure.mts');
  return { report: JSON.parse(written.join('')) as Record<string, unknown>, logged };
}

function repository(): string {
  const project = mkdtempSync(path.join(root, 'project-'));
  shellWith(process.env).checked(project, 'git', ['init', '-b', 'main']);
  return project;
}

describe('measuring the analyzers of a project', () => {
  it('times each analyzer three times and leaves a failed one out of the weights', async () => {
    const json = path.join(root, 'report.json');

    const { report, logged } = await measure(['--project', repository(), '--json', json, '--x']);

    expect(report).toHaveProperty('runs', 3);
    expect(report).toHaveProperty('failed', ['crap']);
    expect(report).not.toHaveProperty('weights.crap');
    expect(report).toHaveProperty('weights.coverage');
    expect(logged.filter((line) => line === 'crap: exit 2\n')).toHaveLength(3);
    expect(JSON.parse(readFileSync(json, 'utf8'))).toEqual(report);
  });

  it.each([
    { name: 'a temporary folder', kept: [] },
    { name: 'the folder it keeps', kept: ['--keep', path.join(root, 'kept')] },
  ])('builds a fixture in $name', async ({ kept }) => {
    const { report } = await measure(['--fixture', 'consumer', '--runs', '1', ...kept]);

    expect(report).toHaveProperty('fixture', 'consumer');
    expect(report).toHaveProperty('runs', 1);
  });

  it('needs a project or a known fixture', async () => {
    await expect(measure(['--fixture', 'other'])).rejects.toThrow('Pass --project <dir>');
  });

  it('refuses a project that is not a git root', async () => {
    await expect(measure(['--project', commands, '--base', 'main'])).rejects.toThrow(
      'is not a git root',
    );
  });

  it('blends a report without costs into nothing', async () => {
    const empty = path.join(root, 'empty.json');
    writeFileSync(empty, '{}\n');

    const { report } = await measure(['--blend', empty]);

    expect(report).toEqual({});
  });
});
