import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { PLUGIN_TABLE_FILE, pluginTable, pluginTableText } from './plugin-table.mts';
import { SCRIPT_TABLE_FILE, scriptTable, scriptTableText } from './script-table.mts';

describe('knip plugin table of the engine', () => {
  it('matches the plugins of the installed knip', async () => {
    expect(readFileSync(PLUGIN_TABLE_FILE, 'utf8')).toBe(pluginTableText(await pluginTable()));
  });

  it('matches the script rules of the installed knip', async () => {
    expect(readFileSync(SCRIPT_TABLE_FILE, 'utf8')).toBe(scriptTableText(await scriptTable()));
  });

  it('names a known check for every plugin that is not enabled by its dependencies', async () => {
    const custom = (await pluginTable())
      .filter((row) => row.enable !== 'dependencies' && row.enable !== 'never')
      .map((row) => row.name);
    expect(custom).toEqual([
      'bun',
      'eslint',
      'github-actions',
      'jest',
      'node',
      'openclaw',
      'pnpm',
      'taskfile',
      'travis',
      'unplugin-vue-router',
      'yarn',
    ]);
  });
});
