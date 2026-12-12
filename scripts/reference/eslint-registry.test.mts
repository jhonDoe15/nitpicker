import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  ESLINT_REGISTRY_PART_FOLDERS,
  eslintPluginRules,
  eslintRegistrySources,
} from './eslint-registry.mjs';
import { nitpickerRules } from '../../languages/typescript/preset/eslint-plugin/index.mts';

const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '../..');

describe("the ESLint plugin's rule map", () => {
  it('is generated from the rule folders, one rule per module that exports `rule`, named after its file', async () => {
    const rules = eslintPluginRules(REPOSITORY_ROOT);

    expect(Object.keys(nitpickerRules.rules)).toEqual(rules.map(({ id }) => id));
    expect(rules.filter(({ id, file }) => path.basename(file, path.extname(file)) !== id)).toEqual(
      [],
    );
    const generated = await eslintRegistrySources(REPOSITORY_ROOT);
    const committed = [...generated.keys()].map((file) => [
      file,
      readFileSync(path.join(REPOSITORY_ROOT, file), 'utf8'),
    ]);
    expect(Object.fromEntries(committed)).toEqual(Object.fromEntries(generated));
    const parts = ESLINT_REGISTRY_PART_FOLDERS.flatMap((folder) =>
      readdirSync(path.join(REPOSITORY_ROOT, folder)).map((name) => `${folder}/${name}`),
    );
    expect(new Set(parts)).toEqual(
      new Set(
        [...generated.keys()].filter((file) =>
          ESLINT_REGISTRY_PART_FOLDERS.some((folder) => file.startsWith(`${folder}/`)),
        ),
      ),
    );
  });

  it('reads a rule once when the pack step has emitted a .mjs file next to its .mts source', () => {
    const root = mkdtempSync(path.join(os.tmpdir(), 'eslint-registry-'));
    try {
      const folder = path.join(root, 'languages/typescript/preset/eslint-plugin/rules/sample');
      mkdirSync(folder, { recursive: true });
      writeFileSync(path.join(folder, 'no-sample.mts'), 'export const rule = {};\n');
      writeFileSync(path.join(folder, 'no-sample.mjs'), 'export const rule = {};\n');
      writeFileSync(path.join(folder, 'no-plain.mjs'), 'export const rule = {};\n');

      expect(eslintPluginRules(root)).toEqual([
        { id: 'no-plain', file: './rules/sample/no-plain.mjs' },
        { id: 'no-sample', file: './rules/sample/no-sample.mts' },
      ]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
