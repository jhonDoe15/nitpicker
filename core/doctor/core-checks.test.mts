import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { coreChecks, nodeCheck } from './core-checks.mts';
import { reportedVersion, versionFound } from './doctor-checks.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-doctor-core-'));
writeFileSync(path.join(root, '.nitpickerrc'), '{}');

vi.stubEnv('GIT_DIR', path.join(root, 'no-repository'));

afterAll(() => {
  vi.unstubAllEnvs();
  rmSync(root, { recursive: true, force: true });
});

function script(name: string, body: string): string {
  const file = path.join(root, name);
  writeFileSync(file, `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  return file;
}

function check(name: string, environment: Record<string, string> = {}) {
  return coreChecks({ projectRoot: root, config: {}, environment }).find(
    (found) => found.name === name,
  );
}

describe('the checks every preset gets from nitpicker doctor', () => {
  it('refuses a Node that is too old', () => {
    expect(nodeCheck('18.19.0').status).toBe('problem');
    expect(nodeCheck('22.9.0').status).toBe('problem');
    expect(nodeCheck('22.14.0').status).toBe('ok');
    expect(nodeCheck('100.0.0').status).toBe('ok');
  });

  it('says a misnamed config is not read', () => {
    expect(check('config')).toEqual({
      name: 'config',
      override: '"preset" in nitpicker.config.json',
      status: 'skipped',
      found:
        '.nitpickerrc is not read. Rename it to nitpicker.config.json to use it. Preset typescript is used.',
    });
  });

  it.skipIf(process.platform === 'win32')('starts the engine it is given', () => {
    const working = script('engine', 'exit 0');
    const broken = script('broken-engine', 'exit 3');

    expect(check('engine', { NITPICKER_ENGINE: working })?.status).toBe('ok');
    expect(check('engine', { NITPICKER_ENGINE: broken })?.found).toBe(
      `${broken} cannot start: exited with status 3`,
    );
  });

  it('says when the findings cache is not usable, or only remote', () => {
    const file = script('not-a-folder', 'exit 0');

    expect(check('findings cache', { NITPICKER_CACHE_DIR: path.join(file, 'cache') })?.status).toBe(
      'skipped',
    );
    expect(check('findings cache', { NITPICKER_CACHE_URL: 'https://cache.invalid' })?.found).toBe(
      'remote only',
    );
  });
});

describe('the versions a tool reports', () => {
  const command = { args: ['--version'], pattern: /tool (\d+(?:\.\d+)+)/u, shell: false };

  it.skipIf(process.platform === 'win32')('reads them, and refuses a tool that fails', () => {
    expect(reportedVersion(script('versioned', 'echo tool 1.2.3'), command)).toBe('1.2.3');
    expect(reportedVersion(script('silent', 'exit 0'), command)).toBeUndefined();
    expect(() => reportedVersion(script('failing', 'echo no >&2; exit 1'), command)).toThrow(
      'cannot start: no',
    );
  });

  it('refuses or skips below the floor, as the table says', () => {
    expect(versionFound('maven', { version: '3.6.0', at: 'mvn' }).status).toBe('problem');
    expect(versionFound('python', { version: '3.9.1', at: 'python' }).status).toBe('skipped');
    expect(versionFound('go', { version: undefined, at: 'go' }).status).toBe('ok');
  });
});

describe('the engine check on a host without an engine binary', () => {
  it.each([
    [
      'linux',
      {
        status: 'problem',
        found: 'no binary for linux-x64; nitpicker does not run without it',
      },
    ],
    [
      'freebsd',
      { status: 'problem', found: 'no binary for freebsd-x64; nitpicker does not run there' },
    ],
  ])('is a problem on %s, since no check runs there', (platform, expected) => {
    const engineHost = { platform, arch: 'x64', root, exists: () => false };
    const found = coreChecks({ projectRoot: root, config: {}, environment: {}, engineHost }).find(
      ({ name }) => name === 'engine',
    );

    expect(found).toEqual({ name: 'engine', override: 'NITPICKER_ENGINE', ...expected });
  });
});

describe('a tool that fails without a word', () => {
  it('is reported with its status', () => {
    const command = { args: ['-e', 'process.exit(3)'], pattern: /x/u, shell: false };

    expect(() => reportedVersion(process.execPath, command)).toThrow(
      `${process.execPath} cannot start: status 3`,
    );
  });
});
