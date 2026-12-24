import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import {
  temporaryProjectMaker,
  temporaryRootMaker,
} from '../../core/test-support/temporary-roots.mts';
import { eslintPluginRules, eslintRegistrySources } from './eslint-registry.mjs';
import { main, referenceModuleFile, reportStale } from './gen-rules.mjs';
import { prepareReference } from './global-setup.mts';
import { kotlinScanModules, kotlinScanRegistrySource } from './kotlin-scan-registry.mjs';
import { pmdRulesetSources } from './pmd-rulesets.mjs';
import { byCodePoint, readRegistryFile } from './registry-files.mjs';

const project = temporaryProjectMaker('registry-problems-');
const temporaryRoot = temporaryRootMaker('registry-empty-');

const PLUGIN = 'languages/typescript/preset/eslint-plugin';
const KOTLIN = 'languages/java/adapters/kotlin';
const RULE = 'export const rule = {};\n';
const SCAN = 'export const kotlinSourceRules = [];\n';
const RULESETS = 'languages/java/gradle/rulesets';

describe('the rule registries', () => {
  it('refuse two rules with one name and a name that is not kebab-case', () => {
    const root = project({
      [`${PLUGIN}/a/twice.mts`]: RULE,
      [`${PLUGIN}/b/twice.mts`]: RULE,
      [`${PLUGIN}/NotKebab.mts`]: RULE,
    });

    expect(() => eslintPluginRules(root)).toThrow(
      /twice is defined twice.*NotKebab\.mts is not kebab-case/u,
    );
  });

  it('format with the Prettier defaults where the repository configures none', async () => {
    const root = project({ [`${PLUGIN}/one.mts`]: RULE, [`${KOTLIN}/one.mts`]: SCAN });

    const eslint = await eslintRegistrySources(root);
    const kotlin = await kotlinScanRegistrySource(root);

    const eager = eslint.get(`${PLUGIN}/registry/eager/eager-1.generated.mts`);
    expect(eager?.split('\n')[0]).toBe('import { rule as ruleOne } from "../../one.mts";');
    expect(kotlin.split('\n')[0]).toBe(
      'import { kotlinSourceRules as rulesOne } from "../../one.mts";',
    );
  });

  it('refuse Kotlin scan modules that do not export their list or share a name', () => {
    const unlisted = project({ [`${KOTLIN}/a.mts`]: 'const kotlinSourceRules = [];\n' });
    const shared = project({ [`${KOTLIN}/x/same.mts`]: SCAN, [`${KOTLIN}/y/same.mts`]: SCAN });

    expect(() => kotlinScanModules(unlisted)).toThrow('Export kotlinSourceRules');
    expect(() => kotlinScanModules(shared)).toThrow('Kotlin scan modules share a name');
  });

  it('refuse a PMD ruleset folder without a head or with a misnamed rule', () => {
    const headless = project({ [`${RULESETS}/a/Rule.xml`]: '<rule name="Rule"></rule>' });
    const misnamed = project({
      [`${RULESETS}/a/ruleset.xml`]: '<ruleset>\n',
      [`${RULESETS}/a/Rule.xml`]: '<rule name="Other"></rule>',
    });

    expect(() => pmdRulesetSources(headless)).toThrow('has no ruleset.xml');
    expect(() => pmdRulesetSources(misnamed)).toThrow('must hold exactly one <rule name="Rule">');
  });

  it('order equal names together and read no file outside the folder', () => {
    expect(byCodePoint('a', 'a')).toBe(0);
    expect(() => readRegistryFile(temporaryRoot(), '../out')).toThrow('is outside');
  });
});

describe('the reference module', () => {
  const both = {
    'core/reference/generate.mts': '',
    'core/reference/generate.mjs': '',
  };

  it.each([
    [true, 'core/reference/generate.mts'],
    [false, 'core/reference/generate.mjs'],
  ])('with type stripping %s opens %s', (stripsTypes, file) => {
    const root = project(both);

    expect(referenceModuleFile(root, stripsTypes)).toBe(path.join(root, file));
  });

  it('says how to build the module that is missing', () => {
    expect(() => referenceModuleFile(temporaryRoot(), true)).toThrow(
      'core/reference/generate.mjs is missing',
    );
  });
});

describe('preparing the rule reference for a test run', () => {
  function runner(failing?: string) {
    return vi.fn<(script: URL, options: readonly string[]) => boolean>(
      (_script, options) => (options[0] ?? 'emit') !== failing,
    );
  }

  it('emits for a Node.js that cannot strip types and cleans up afterwards', () => {
    const run = runner();

    prepareReference({ run, stripsTypes: false })?.();

    expect(run.mock.calls.map(([, options]) => options)).toEqual([[], ['--data'], ['--clean']]);
  });

  it('leaves nothing to clean with type stripping', () => {
    expect(prepareReference({ run: runner(), stripsTypes: true })).toBeUndefined();
  });

  it.each([
    [false, 'emit', 'Emitting the TypeScript modules failed', 1],
    [false, '--data', 'Building the rule reference data failed', 3],
    [true, '--data', 'Building the rule reference data failed', 1],
  ])('with type stripping %s fails when %s fails', (stripsTypes, failing, message, calls) => {
    const run = runner(failing);

    expect(() => prepareReference({ run, stripsTypes })).toThrow(message);
    expect(run).toHaveBeenCalledTimes(calls);
  });
});

describe('gen-rules', () => {
  it('prints its usage for an option it does not know', async () => {
    const write = vi.fn<(text: string) => void>();

    expect(await main(['--nope'], { stderr: { write } })).toBe(2);
    expect(write).toHaveBeenCalledExactlyOnceWith(expect.stringContaining('Usage:'));
  });

  it('finds the committed registries and data current', async () => {
    const write = vi.fn<(text: string) => void>();

    expect(await main(['--check'], { stderr: { write } })).toBe(0);
    expect(write).not.toHaveBeenCalled();
  });

  it.each([
    [['a.json'], 1, [['Stale (run npm run gen:rules): a.json\n']]],
    [[], 0, []],
  ])('reports the stale files %o', (stale, code, lines) => {
    const write = vi.fn<(text: string) => void>();
    const reference = {
      referenceDataFiles: () => new Map<string, string>(),
      staleReferenceFiles: () => stale,
    };

    expect(reportStale(new Map(), reference, { write })).toBe(code);
    expect(write.mock.calls).toEqual(lines);
  });
});
