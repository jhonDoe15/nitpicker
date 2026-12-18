import { findPackageJSON } from 'node:module';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { tempProjects } from '../../eslint-config/test-support/temp-projects.mts';
import { runnerTypeFiles } from './runner-type-files.mts';

vi.mock('node:module', async (importOriginal) => {
  const original = await importOriginal<typeof import('node:module')>();
  return { ...original, findPackageJSON: vi.fn(original.findPackageJSON) };
});

const projectWith = tempProjects('nitpicker-runner-type-files-');

const globalsOn = { 'vitest.config.ts': 'export default { test: { globals: true } };' };
const vitestInstalled = {
  'node_modules/vitest/package.json': JSON.stringify({ name: 'vitest', version: '1.0.0' }),
  'node_modules/vitest/globals.d.ts': 'declare const it: unknown;',
};
const tsconfig = (types: string[]) => ({
  'tsconfig.json': JSON.stringify({ compilerOptions: { types } }),
});

function typeFiles(files: Record<string, string>, runner = 'vitest'): string[] {
  const projectDirectory = projectWith(files);
  return runnerTypeFiles(runner, { projectDirectory, extended: 'tsconfig.json' });
}

describe('the type files a runner needs', () => {
  it('lists the Vitest globals file of an installed Vitest that the project turns globals on for', () => {
    const files = { ...globalsOn, ...vitestInstalled, ...tsconfig(['node']) };

    expect(typeFiles(files)).toEqual(['node_modules/vitest/globals.d.ts']);
  });

  it.each([
    ['another runner', { ...globalsOn, ...vitestInstalled, ...tsconfig([]) }, 'jest'],
    ['globals left off', { ...vitestInstalled, ...tsconfig([]) }, 'vitest'],
    [
      'the globals types already set',
      { ...globalsOn, ...vitestInstalled, ...tsconfig(['vitest/globals']) },
      'vitest',
    ],
    ['no installed Vitest', { ...globalsOn, ...tsconfig([]) }, 'vitest'],
    [
      'an installed Vitest without a globals file',
      {
        ...globalsOn,
        ...tsconfig([]),
        'node_modules/vitest/package.json': JSON.stringify({ name: 'vitest' }),
      },
      'vitest',
    ],
  ])('lists nothing for %s', (_name, files, runner) => {
    expect(typeFiles(files, runner)).toEqual([]);
  });

  it('reads the globals setting from a config higher up in the repository', () => {
    const root = projectWith({
      '.git/HEAD': 'ref: refs/heads/main\n',
      ...globalsOn,
      ...vitestInstalled,
      'app/tsconfig.json': '{}',
    });

    expect(
      runnerTypeFiles('vitest', {
        projectDirectory: path.join(root, 'app'),
        extended: 'tsconfig.json',
      }),
    ).toEqual(['../node_modules/vitest/globals.d.ts']);
  });

  it('lists nothing when Vitest has no manifest to find', () => {
    vi.mocked(findPackageJSON).mockReturnValueOnce(undefined);

    expect(typeFiles({ ...globalsOn, ...vitestInstalled, ...tsconfig([]) })).toEqual([]);
  });

  it('does not hide a failure that is not a missing package', () => {
    vi.mocked(findPackageJSON).mockImplementationOnce(() => {
      throw new Error('disk failure');
    });

    expect(() => typeFiles({ ...globalsOn, ...tsconfig([]) })).toThrow('disk failure');
  });
});
