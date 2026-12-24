import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { DEFAULT_LEGACY_INVENTORY } from '../../../shared/inventory/legacy-inventory.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { directWriter } from '../engine/writer.mts';
import { lowerBaseline } from './lower-baseline.mts';

const { temporaryRoot } = useGitFixtures();

function site(file: string, rule: string, count: unknown) {
  return { file, rule, source: 'x', count };
}

function lower(inventory: string, fixedFindings: readonly string[], selectedRules: string[] = []) {
  const projectRoot = temporaryRoot('nitpicker-lower-');
  writeFiles(projectRoot, { [DEFAULT_LEGACY_INVENTORY]: inventory });
  const result = lowerBaseline({
    projectRoot,
    writer: directWriter(projectRoot),
    config: {},
    selectedRules,
    fixedFindings,
  });
  return { result, text: readFileSync(path.join(projectRoot, DEFAULT_LEGACY_INVENTORY), 'utf8') };
}

const fixed = (file: string, rule: string) => `${file}:1 ${rule} (recipe)`;
import { configuredInventory } from './baseline-types.mts';

describe('lowerBaseline', () => {
  it('lowers the site of a fixed finding and keeps a file without a final newline so', () => {
    const inventory = JSON.stringify({ sites: [site('a.ts', 'no-var', 3)] });

    const { result, text } = lower(inventory, [
      fixed('a.ts', 'eslint/no-var'),
      'a line that names no finding',
    ]);

    expect(result).toEqual({
      notes: [`${DEFAULT_LEGACY_INVENTORY}: lowered the allowance for no-var in a.ts from 3 to 2`],
      changed: [DEFAULT_LEGACY_INVENTORY],
      errors: [],
    });
    expect(text).toBe(JSON.stringify({ sites: [site('a.ts', 'no-var', 2)] }));
  });

  it('removes a site that reaches zero and keeps the indent and final newline', () => {
    const inventory = `${JSON.stringify({ sites: [site('a.ts', 'no-var', 1)] }, undefined, 4)}\n`;

    const { result, text } = lower(inventory, [fixed('a.ts', 'no-var'), fixed('a.ts', 'no-var')]);

    expect(result.notes).toEqual([
      `${DEFAULT_LEGACY_INVENTORY}: lowered the allowance for no-var in a.ts from 1 to 0 (entry removed)`,
    ]);
    expect(text).toBe(`${JSON.stringify({ sites: [] }, undefined, 4)}\n`);
  });

  it.each([
    ['a count that is not a number', [site('a.ts', 'no-var', 'two')]],
    ['a count that is not whole', [site('a.ts', 'no-var', 1.5)]],
    ['an allowance already at zero', [site('a.ts', 'no-var', 0)]],
    ['no site of the file', [site('b.ts', 'no-var', 2)]],
  ])('leaves %s as it is', (_name, sites) => {
    const inventory = JSON.stringify({ sites });

    expect(lower(inventory, [fixed('a.ts', 'no-var')])).toEqual({
      result: { notes: [], changed: [], errors: [] },
      text: inventory,
    });
  });

  it('says why it left several matching sites, and a selected rule with no counted fix', () => {
    const inventory = JSON.stringify({
      sites: [site('a.ts', 'no-var', 1), site('a.ts', 'no-var', 2), site('b.ts', 'eqeqeq', 1)],
    });

    const { result } = lower(
      inventory,
      [fixed('a.ts', 'no-var')],
      ['eslint/eqeqeq', 'eslint/curly'],
    );

    expect(result).toEqual({
      notes: [
        `${DEFAULT_LEGACY_INVENTORY}: left the allowances for no-var in a.ts as is, because several sites match it and a fix does not say which one it removed`,
        `${DEFAULT_LEGACY_INVENTORY}: left the allowances for eslint/eqeqeq as is, because no fix of it was applied and counted`,
      ],
      changed: [],
      errors: [],
    });
  });
});

describe('configuredInventory', () => {
  it('reads the inventory path of a config that names one', () => {
    expect([
      configuredInventory({ legacyInventory: 'legacy.json' }),
      configuredInventory({}),
    ]).toEqual(['legacy.json', undefined]);
  });
});
