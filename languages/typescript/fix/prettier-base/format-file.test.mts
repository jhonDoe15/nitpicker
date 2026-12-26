import path from 'node:path';
import * as prettier from 'prettier';
import { describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { formatOne } from './format-file.mts';
import { ignoreOptions, inputOf, layersOf, type Layers } from './prettier-runner-types.mts';

const ROOT = '/nitpicker-no-such-project';
const UGLY = 'const a  =  1\n';
const FORMATTED = 'const a = 1;\n';

function inputFor(layered: boolean) {
  return { layered, projectRoot: ROOT, files: [] };
}

function layersWith(overrides: Partial<Layers> = {}): Layers {
  return {
    precedence: ['nitpicker'],
    policyOptions: {},
    policyIgnorePath: undefined,
    projectRoot: ROOT,
    liveProjectRoot: ROOT,
    ...overrides,
  };
}

function format(
  name: string,
  source: string,
  { layered = false, layers = layersWith(), formatter = prettier } = {},
) {
  return formatOne(
    formatter,
    { input: inputFor(layered), layers },
    { path: name, filePath: path.join(ROOT, name), source },
  );
}

describe('formatOne', () => {
  it.each([false, true])('formats a file, layered %s', async (layered) => {
    await expect(format('a.ts', UGLY, { layered })).resolves.toEqual({
      path: 'a.ts',
      formatted: FORMATTED,
    });
  });

  it('skips a file of a kind Prettier has no parser for', async () => {
    await expect(format('a.unknown', UGLY)).resolves.toEqual({ path: 'a.unknown', ignored: true });
  });

  it('marks a file it cannot parse', async () => {
    await expect(format('a.ts', 'const = ;\n')).resolves.toEqual({
      path: 'a.ts',
      unparsable: true,
    });
  });

  it('reports a failure that is not about the source', async () => {
    const layers = layersWith({ policyOptions: { printWidth: 'wide' } });

    await expect(format('a.ts', UGLY, { layers })).resolves.toEqual({
      path: 'a.ts',
      error: 'Invalid printWidth value. Expected an integer, but received "wide".',
    });
  });

  it('reports a failure without the colors its message carries', async () => {
    const failure = new Error('Invalid \u001B[31mprintWidth\u001B[39m value.');
    const formatter = { ...prettier, getFileInfo: vi.fn().mockRejectedValue(failure) };

    await expect(format('a.ts', UGLY, { formatter })).resolves.toEqual({
      path: 'a.ts',
      error: 'Invalid printWidth value.',
    });
  });

  it('reports a thrown value that is not an Error', async () => {
    const formatter = { ...prettier, getFileInfo: vi.fn().mockRejectedValue('stopped') };

    await expect(format('a.ts', UGLY, { formatter })).resolves.toEqual({
      path: 'a.ts',
      error: 'stopped',
    });
  });
});

describe('layersOf', () => {
  const policy = path.join(PACKAGE_ROOT, 'languages/typescript/preset/defaults/.prettierrc.json');

  it('reads the policy options and the ignore path from the arguments', () => {
    const layers = layersOf(inputOf('{"projectRoot":"/p"}'), ['node', 'run', policy, '/ignore']);

    expect([layers.policyIgnorePath, layers.projectRoot]).toEqual(['/ignore', '/p']);
    expect(ignoreOptions(layers)).toEqual({ ignorePath: '/ignore' });
  });

  it('refuses to run without a policy file', () => {
    expect(() => layersOf(inputOf('{}'), [])).toThrow(/^ENOENT: no such file or directory/u);
  });

  it('gives no ignore option without an ignore path', () => {
    expect(ignoreOptions(layersWith())).toEqual({});
  });
});
