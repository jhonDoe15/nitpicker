import { mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { PRESET_IDS } from '../../shared/languages/presets.mts';
import { consumerCommands } from '../test-support/installed-consumer.mts';
import { PACKAGE_ROOT as untypedPackageRoot } from '../tooling/tool-resolution.mts';

const packageRoot: string = untypedPackageRoot;
const enabled = process.env['NITPICKER_INSTALLED_TEST'] === '1';
const { checked, command } = consumerCommands({ ...process.env, NO_COLOR: '1' });
const suite = enabled ? describe : describe.skip;

suite('packed nitpicker alone in an empty folder', () => {
  let root: string;
  beforeAll(() => {
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker consumer-empty-'));
    checked(packageRoot, 'npm', ['pack', '--pack-destination', root]);
    const tarball = readdirSync(root).find((file) => file.endsWith('.tgz'));
    if (tarball === undefined) {
      throw new Error(`npm pack left no tarball in ${root}`);
    }
    checked(root, 'npx', ['--yes', 'npm@11', 'install', '--no-audit', '--no-fund', `./${tarball}`]);
  }, 600_000);
  afterAll(() => {
    if (root) rmSync(root, { recursive: true, force: true });
  }, 120_000);

  it.each(PRESET_IDS)('loads the %s preset', (preset) => {
    const table = './node_modules/nitpicker/core/languages/language-table.mjs';
    const script = `const table = await import('${table}'); await table.loadLanguages(['${preset}']);`;
    const { status, output } = command(root, process.execPath, [
      '--input-type=module',
      '--eval',
      script,
    ]);
    expect(status, output).toBe(0);
  });
});
