import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../../test-runners/test-support/test-options.mts';
import { findingsOf, policyExport } from '../../typed/tooling.mts';
import { graphImports } from '../../typed/repository.mts';
import { policyFile, spawnNodeTool } from './tooling.mts';

const tree = scratchTrees('area-tooling-');

describe('the tools of a quality area', () => {
  it('reports a tool that cannot be started', () => {
    const options = testOptions({ projectRoot: path.join(tree({}), 'absent') });

    expect(() => spawnNodeTool({ options, arguments_: ['--version'] })).toThrow('ENOENT');
  });

  it.each([
    ['no path', () => undefined],
    ['an empty path', () => ''],
    ['an absolute path', (root: string) => root],
  ])('refuses %s as a companion config', (_name, relativeOf) => {
    const root = tree({ 'a/b.json': '{}' });

    expect(() => policyFile(root, relativeOf(root))).toThrow(
      'Mutation companion config must be a relative path',
    );
  });

  it.each(['..', '../x.json', 'a'])('refuses the companion config %s', (relative) => {
    const root = tree({ 'a/b.json': '{}' });

    expect(() => policyFile(root, relative)).toThrow(
      `Mutation companion config must stay within the policy root: ${relative}`,
    );
  });

  it('takes a companion config inside the policy root', () => {
    const root = tree({ 'a/b.json': '{}' });

    expect(policyFile(root, 'a/b.json')).toBe(path.join(root, 'a/b.json'));
  });

  it('refuses a policy module without the export and a result that is not a list', async () => {
    const root = tree({ 'm.mjs': 'export const other = 1;\n' });

    await expect(policyExport(testOptions({ policyRoot: root }), 'm.mjs', 'run')).rejects.toThrow(
      'm.mjs does not export run',
    );
    expect(() => findingsOf({})).toThrow('The policy analyzer did not return a list of findings');
    expect(findingsOf([])).toEqual([]);
  });

  it('finds no imports in a graph without modules', () => {
    const project = { isSourceFile: () => true, projectRoot: '/p' };

    expect(graphImports({}, project)).toEqual([]);
  });
});

describe("the engine's log", () => {
  it('is not passed to a Node tool, which runs the code of the project', () => {
    const options = testOptions({ projectRoot: tree({}) });
    const script = 'process.stdout.write(process.env.NITPICKER_ENGINE_CRASHES ?? "none")';

    const result = spawnNodeTool({
      options,
      arguments_: ['--eval', script],
      environment: { NITPICKER_ENGINE_CRASHES: '/log' },
    });

    expect(result.stdout).toBe('none');
  });
});
