import { chmodSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { compareProject, type Setting } from './measure.mts';

const PROGRAM = `
const { appendFileSync, writeFileSync } = require('node:fs');
const args = process.argv.slice(2);
const own = process.env.NITPICKER_JAVA_RUNNER === 'own';
const finding = { tool: 't', rule: own ? process.env.OWN_RULE : 'r', path: 'p', identity: 'i', message: args[0] };
if (!process.env.ASK_NOTHING) appendFileSync(process.env.NITPICKER_COMPARE_TASKS, (own ? 'nitpickerAnswer' : 'nitpickerJava') + '\\n');
writeFileSync(args[args.indexOf('--output') + 1] + '/findings.json', JSON.stringify([finding]));
process.stderr.write(own ? 'own ran\\n' : 'tasks ran\\n');
process.stdout.write('{}');
`;

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-compare-test-'));
const nitpicker = path.join(root, 'program.cjs');
writeFileSync(nitpicker, PROGRAM);
writeFileSync(path.join(root, 'gradlew'), '#!/bin/sh\n');
chmodSync(path.join(root, 'gradlew'), 0o755);

afterEach(() => {
  vi.unstubAllEnvs();
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

async function compared(
  given: readonly string[],
  ownRule: string,
): Promise<{ exit: number; out: string[]; errors: string }> {
  const out: string[] = [];
  const errors: string[] = [];
  const setting: Setting = {
    environment: { ...process.env, OWN_RULE: ownRule, GRADLE_USER_HOME: path.join(root, 'home') },
    nitpicker,
    stdout: (text) => out.push(text),
    stderr: (text) => errors.push(text),
  };
  const exit = await compareProject(given, setting);
  return { exit, out: out.join('').split('\n').slice(2), errors: errors.join('') };
}

describe.skipIf(process.platform === 'win32')('a project checked both ways', () => {
  it('runs nitpicker once with each runner', async () => {
    expect(await compared([root], 'r')).toEqual({
      exit: 0,
      out: ['No differences', ''],
      errors: 'tasks ran\nown ran\ntasks ran\nown ran\n',
    });
  });

  it('prints what only one side reports, for a whole project unless a base is named', async () => {
    const all = await compared([root], 's');
    const based = await compared([root, '--base', 'main'], 's');

    expect([all.exit, all.out[0], based.out[0]]).toEqual([
      1,
      'findings, Gradle tasks only: findings ["t","r","p","i","--all",null,null]',
      'findings, Gradle tasks only: findings ["t","r","p","i","--base",null,null]',
    ]);
  });

  it('exits 2, not 1, when it cannot work at all', async () => {
    const errors: string[] = [];
    const exit = await compareProject([root], {
      environment: { ...process.env, GRADLE_USER_HOME: nitpicker },
      nitpicker,
      stdout: () => undefined,
      stderr: (text) => errors.push(text),
    });

    expect([exit, errors.join('').includes('ENOTDIR')]).toEqual([2, true]);
  });

  it('says when Gradle cannot be stopped or never records a build', async () => {
    const bare = mkdtempSync(path.join(tmpdir(), 'nitpicker-compare-bare-'));
    vi.stubEnv('HOME', bare);
    const said: string[] = [];
    const exit = await compareProject([bare], {
      environment: { PATH: '', ASK_NOTHING: '1' },
      nitpicker,
      stdout: (text) => said.push(text),
      stderr: (text) => said.push(text),
    });
    rmSync(bare, { recursive: true, force: true });

    expect([exit, said.join('').includes('Could not stop the Gradle daemons')]).toEqual([2, true]);
  });

  it('leaves no init script behind', async () => {
    await compared([root], 'r');

    expect(readdirSync(path.join(root, 'home', 'init.d'))).toEqual([]);
  });

  it.each([[[]], [['/no/such/folder']], [[root, '--project', 'a']]])(
    'says how to call it for %j',
    async (given) => {
      const { exit, errors } = await compared(given, 'r');

      expect([exit, errors.split(' ')[0]]).toEqual([2, 'Usage:']);
    },
  );
});
