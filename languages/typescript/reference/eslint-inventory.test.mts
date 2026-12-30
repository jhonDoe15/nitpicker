import { readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  ESLINT_CONFIGS,
  ESLINT_VARIANTS,
  configOfModule,
  inventoryOfConfigs,
  readEslintInventory,
  variantEnvironment,
  variantOf,
  variantProject,
} from './eslint-inventory.mts';

const roots: string[] = [];

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

async function liveInventory(variant: string) {
  const root = variantProject(variant);
  roots.push(root);
  for (const [name, value] of Object.entries(variantEnvironment(root))) {
    vi.stubEnv(name, value);
  }
  const configs = await Promise.all(
    ESLINT_CONFIGS.map(
      async ([tool, url]) =>
        [tool, configOfModule(await import(`${url.href}?variant=${variant}`))] as const,
    ),
  );
  return inventoryOfConfigs({ configs, cwd: root, files: variantOf(variant).files });
}

describe('the built ESLint inventory of the rule reference', () => {
  it.each(Object.keys(ESLINT_VARIANTS))(
    'lists the rules the %s configs turn on (run npm run gen:rules -- --data)',
    async (variant) => {
      expect(await liveInventory(variant)).toEqual(readEslintInventory()[variant]);
    },
  );

  it('turns the React rules on for the React variants only', () => {
    const inventory = readEslintInventory();
    expect(
      Object.keys(ESLINT_VARIANTS).filter((variant) =>
        Object.keys(inventory[variant] ?? {}).some((rule) => rule.startsWith('react-x/')),
      ),
    ).toEqual(['typescript-react', 'javascript-react']);
  });

  it('has an inventory for each variant and nothing else', () => {
    expect(Object.keys(readEslintInventory())).toEqual(Object.keys(ESLINT_VARIANTS));
  });
});

describe('the ESLint inventory file', () => {
  it('is build output, so two rule changes never merge into one committed file', () => {
    expect(
      readFileSync(path.resolve(import.meta.dirname, '../../../.gitignore'), 'utf8')
        .split('\n')
        .filter((line) => line.includes('eslint-inventory')),
    ).toEqual(['languages/typescript/reference/eslint-inventory.json']);
  });
});
