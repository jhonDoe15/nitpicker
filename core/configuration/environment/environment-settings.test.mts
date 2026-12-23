import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { assertEnvironmentSettings } from './environment-settings.mts';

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
