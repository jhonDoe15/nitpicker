import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { workspaceImportsIn, workspaceSourceIn } from './workspace-sources.mts';
import { analyzeTestRuntime } from '../analyze.mts';

vi.mock('node:fs', async (importOriginal) => {
  const original = await importOriginal<typeof import('node:fs')>();
  const native = vi.fn(original.realpathSync.native);
  return { ...original, realpathSync: Object.assign(vi.fn(original.realpathSync), { native }) };
});

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-workspace-sources-'));
const project = path.join(root, 'packages/app');
for (const file of [
  'packages/app/src/a.ts',
  'packages/lib/src/uniq.ts',
  'packages/lib/src/uniq.test.ts',
  'packages/lib/test/helpers.ts',
  'node_modules/left-pad/index.js',
]) {
  mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
  writeFileSync(path.join(root, file), 'export {};\n');
}
mkdirSync(path.join(project, 'node_modules/@scope'), { recursive: true });
symlinkSync(path.join(root, 'packages/lib'), path.join(project, 'node_modules/@scope/lib'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('a module of another workspace package', () => {
  const isWorkspaceSource = workspaceSourceIn(project);

  it.each(['../lib/src/uniq.ts', 'node_modules/@scope/lib/src/uniq.ts'])(
    'is production code a test may reach: %s',
    (source) => {
      expect(isWorkspaceSource(source)).toBe(true);
    },
  );

  it.each([
    '../lib/src/uniq.test.ts',
    '../lib/test/helpers.ts',
    '../../node_modules/left-pad/index.js',
    'src/a.ts',
    '../lib/src/missing.ts',
  ])(
    'is not, when it is a test, an installed library, the project itself or missing: %s',
    (source) => {
      expect(isWorkspaceSource(source)).toBe(false);
    },
  );
});

describe('a project folder that does not exist', () => {
  it('still tells the workspace packages next to it from its own files', () => {
    const isWorkspaceSource = workspaceSourceIn(path.join(root, 'packages/gone'));

    expect([isWorkspaceSource('../lib/src/uniq.ts'), isWorkspaceSource('src/a.ts')]).toEqual([
      true,
      false,
    ]);
  });

  it('does not hide a failure that is not a missing file', () => {
    const isWorkspaceSource = workspaceSourceIn(project);
    vi.mocked(realpathSync.native).mockImplementationOnce(() => {
      throw new Error('disk failure');
    });

    expect(() => isWorkspaceSource('../lib/src/uniq.ts')).toThrow('disk failure');
  });
});

describe('a test that names a sibling package', () => {
  const lib = path.join(root, 'packages/lib');

  it('finds the sibling production code, and whether the import runs it', () => {
    writeFileSync(path.join(lib, 'package.json'), '{"name":"@scope/lib","main":"src/uniq.ts"}');
    writeFileSync(path.join(project, 'package.json'), '{"name":"app"}');
    writeFileSync(
      path.join(project, 'src/a.test.ts'),
      [
        "import { uniq } from '@scope/lib';",
        "import type { Uniq } from '@scope/lib/src/uniq';",
        "import { helper } from '@scope/lib/test/helpers';",
        "import pad from 'left-pad';",
        "import { a } from './a';",
      ].join('\n'),
    );

    expect(workspaceImportsIn(project)('src/a.test.ts')).toEqual([
      { specifier: '@scope/lib', target: '../lib/src/uniq.ts', runtime: true },
      { specifier: '@scope/lib/src/uniq', target: '../lib/src/uniq.ts', runtime: false },
    ]);
  });
});

describe('the runtime of a test that names a sibling package', () => {
  const file = 'src/b.test.ts';
  const category = (dependencies: readonly object[]) =>
    analyzeTestRuntime({ modules: [{ source: file, dependencies }] }, { projectRoot: project })
      .tests[0]?.category;

  it('counts the import as type-only when it does not run the package', () => {
    writeFileSync(path.join(project, file), "import type { Uniq } from '@scope/lib';\n");

    expect(category([])).toBe('type-only-production-dependency');
  });

  it('leaves a name that the dependency graph resolved inside the project alone', () => {
    writeFileSync(path.join(project, file), "import '@scope/lib';\n");

    expect(category([{ module: '@scope/lib', resolved: file }])).toBe('no-production-runtime');
  });
});
