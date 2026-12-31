import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { HEAD_POLICY_ENV } from '../../../../shared/head-policy.mts';
import { checkedFindings, configNotLoaded } from '../prettier/formatting-findings.mts';
import { writeFileTree } from '../test-support/file-tree.mts';
import { realDirectoryMaker } from '../test-support/temporary-roots.mts';
import { runPrettier } from './prettier.mts';
import type { NodeToolResult } from './shared.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

afterEach(() => {
  vi.unstubAllEnvs();
});

function options(files: Readonly<Record<string, string>>): Parameters<typeof runPrettier>[0] {
  const root = temporaryDirectory('nitpicker-prettier-check-');
  writeFileTree(root, { 'prettier.json': '{}', ignore: '', ...files });
  return {
    analyzerName: 'prettier-format',
    kind: 'prettier',
    projectRoot: root,
    policyRoot: root,
    toolRoot: PACKAGE_ROOT,
    liveProjectRoot: PACKAGE_ROOT,
    configRelativePath: 'prettier.json',
    ignoreRelativePath: 'ignore',
    includeOnly: undefined,
    exclude: undefined,
    patterns: ['src/**/*.ts'],
    environment: process.env,
  };
}

function usePolicy(policy: object): void {
  const root = temporaryDirectory('nitpicker-prettier-policy-');
  writeFileTree(root, { 'policy.json': JSON.stringify(policy) });
  vi.stubEnv(HEAD_POLICY_ENV, path.join(root, 'policy.json'));
}

function answering(result: Partial<NodeToolResult>) {
  return () => ({ status: 0, stdout: '', stderr: '', ...result });
}

describe('the requirements of a Prettier check', () => {
  it('needs an ignore file', async () => {
    const request = { ...options({}), ignoreRelativePath: undefined };

    await expect(runPrettier(request)).rejects.toThrow(
      new Error('Prettier requires --ignore-path'),
    );
  });

  it('finds nothing where no file matches', async () => {
    await expect(runPrettier(options({}))).resolves.toEqual([]);
  });

  it('refuses to overwrite a temporary policy file', async () => {
    const request = options({
      'src/a.ts': '',
      'project/src/a.ts': '',
      'project/.nitpicker-diff-prettierignore': '',
    });
    const projectRoot = path.join(request.projectRoot, 'project');

    await expect(runPrettier({ ...request, projectRoot })).rejects.toThrow(
      new Error('Temporary Prettier policy path already exists'),
    );
  });
});

describe('a Prettier check that runs one file at a time', () => {
  it.each([
    [
      'fails without naming a file',
      { status: 2, stderr: 'boom' },
      /^prettier exited with 2: boom/u,
    ],
    [
      'reports differences without naming a file',
      { status: 1 },
      /^Prettier reported formatting differences without file paths$/u,
    ],
  ])('stops when Prettier %s', async (_name, result, message) => {
    usePolicy({ exclude: ['**/*.generated.ts'] });

    await expect(
      runPrettier(options({ 'src/a.ts': 'export const a  = 1\n' }), answering(result)),
    ).rejects.toThrow(message);
  });
});

describe('a Prettier check under followed conventions', () => {
  it('reports what Prettier would change under them, settled files or not', async () => {
    usePolicy({ conventions: { 'prettier.quotes': 'double' } });

    const findings = await runPrettier(
      options({
        'src/double.ts': 'export const a = "a";\n',
        'src/single.ts': "export const a = 'a';\n",
      }),
    );

    expect(findings.map((finding) => finding.path)).toEqual(['src/single.ts']);
  });
});

describe('the findings of one formatted file', () => {
  const checked = { tool: 'prettier-format', relativePath: 'a.ts' };

  it('are none when formatting changes nothing', () => {
    expect(checkedFindings({ ...checked, source: 'a;\n' }, { formatted: 'a;\n' })).toEqual([]);
  });

  it('number two equal differences', () => {
    const findings = checkedFindings(
      { ...checked, source: 'a\nkeep;\na\n' },
      { formatted: 'a;\nkeep;\na;\n' },
    );
    const [first, second] = findings.map(({ identity }) => identity);

    expect(second).toBe(`${String(first)}#1`);
  });
});

describe("a project's own Prettier config that cannot be loaded", () => {
  it('is named once with the first line of the reason', () => {
    const errors = [new Error('broken\ndetail'), new Error('later')];

    expect(configNotLoaded('prettier-format', errors).map(({ message }) => message)).toEqual([
      "Prettier could not load the project's own config (broken), so the files it covers were " +
        'checked without it. Install the package the config names where the ' +
        "project's package.json can resolve it, or point the config at a file.",
    ]);
  });
});
