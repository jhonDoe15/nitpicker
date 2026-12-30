import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { parse } from 'yaml';
import { fieldAt } from '../../../scripts/json/fields.mts';
import { fieldOf, listOf } from '../../../shared/values/readers.mts';
import { assertEngine, assertEnvironmentSettings, shipsEngine } from './environment-settings.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-environment-'));
const file = path.join(root, 'engine');
writeFileSync(file, '');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('environment settings checked before a run', () => {
  it.each([{}, { NITPICKER_ENGINE: '' }, { NITPICKER_ENGINE: 'off' }, { NITPICKER_ENGINE: file }])(
    'accepts %o',
    (environment) => {
      expect(() => {
        assertEnvironmentSettings(environment, root);
      }).not.toThrow();
    },
  );

  it.each([path.join(root, 'missing'), root])('refuses %s as the engine', (engine) => {
    expect(() => {
      assertEnvironmentSettings({ NITPICKER_ENGINE: engine }, root);
    }).toThrow(`NITPICKER_ENGINE is "${engine}", which is not a file.`);
  });

  it('names the value of a parallelism that is not a positive integer', () => {
    expect(() => {
      assertEnvironmentSettings({ NITPICKER_MAX_PARALLEL: '0' }, root);
    }).toThrow('NITPICKER_MAX_PARALLEL must be a positive integer, not "0"');
  });

  it.each([path.join(root, 'missing'), file])('refuses %s as the temporary folder', (folder) => {
    expect(() => {
      assertEnvironmentSettings({}, folder);
    }).toThrow(`The temporary folder "${folder}" is not a folder. Set TMPDIR`);
  });
});

describe('the platforms nitpicker ships an engine for', () => {
  const bare = { platform: 'freebsd', arch: 'x64', root, exists: () => false };

  it('are the ones the release builds', () => {
    const workflow = path.resolve(
      import.meta.dirname,
      '../../../.github/workflows/engine-binaries.yml',
    );
    const rows = listOf(
      fieldAt(
        parse(readFileSync(workflow, 'utf8')),
        'jobs',
        'binary',
        'strategy',
        'matrix',
        'include',
      ),
    );
    const built = rows.map((row) => String(fieldOf(row, 'name')).split('-'));

    expect(built).toHaveLength(6);
    expect(built.every(([platform = '', arch = '']) => shipsEngine({ platform, arch }))).toBe(true);
  });

  it.each([
    ['freebsd', 'x64'],
    ['linux', 'arm'],
  ])('leave out %s on %s, which stops a run and names what is supported', (platform, arch) => {
    expect(() => {
      assertEngine({}, { ...bare, platform, arch });
    }).toThrow(
      `nitpicker has no engine for ${platform}-${arch}, so a check cannot run here. ` +
        'It runs on Linux, macOS and Windows, each on x64 and arm64. See https://',
    );
  });

  it('do not matter to a run with an engine built there, or with the engine turned off', () => {
    expect(() => {
      assertEngine({}, { ...bare, exists: () => true });
      assertEngine({ NITPICKER_ENGINE: 'off' }, bare);
    }).not.toThrow();
  });
});

describe('an engine that is missing on a platform nitpicker ships one for', () => {
  const host = { platform: 'win32', arch: 'arm64', root, exists: () => false };
  const packaged = path.join(root, 'engine', 'bin', 'win32-arm64', 'nitpicker-engine.exe');
  const missing =
    'The nitpicker engine for win32-arm64 is missing, so a check cannot run: ' +
    `there is no ${packaged}. `;

  it('stops a run and says to install nitpicker again', () => {
    expect(() => {
      assertEngine({}, host);
    }).toThrow(
      `${missing}Install nitpicker again on this machine, with every file of its package: a step that ` +
        'copies or prunes node_modules can leave the engine out. See https://',
    );
  });

  it('is to be built in a checkout of nitpicker', () => {
    const sources = path.join(root, 'engine', 'Cargo.toml');

    expect(() => {
      assertEngine({}, { ...host, exists: (place) => place === sources });
    }).toThrow(
      `${missing}This is a checkout of nitpicker, so build the engine in it: ` +
        '(cd engine && CARGO_PROFILE_RELEASE_LTO=false cargo build --release). See https://',
    );
  });

  it('does not matter when the engine is turned off', () => {
    expect(() => {
      assertEngine({ NITPICKER_ENGINE: 'off' }, host);
    }).not.toThrow();
  });
});
