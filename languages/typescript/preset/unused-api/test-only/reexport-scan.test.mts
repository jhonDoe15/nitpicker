import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { resolveLayoutFor } from '../../layout.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { codeFilesUnder } from '../walked-files.mts';
import { loadPackages } from '../workspace/packages.mts';
import { engineUses } from './engine/engine-scan.mts';
import { publicFilesOf, reexportScan } from './reexported-exports.mts';

const { projectWith } = useTemporaryProjects('nitpicker-reexport-scan-', { resolveSymlinks: true });

const FILES = {
  'package.json': '{"name":"app","private":true}',
  'src/main.ts': "export { serve } from './serve';\n",
  'src/serve.ts': 'export function serve() {}\n',
};

function scanned(test: Record<string, string>, environment: NodeJS.ProcessEnv = process.env) {
  const projectRoot = projectWith({ ...FILES, ...test });
  const layout = resolveLayoutFor({ layout: {} });
  const packagesInfo = loadPackages(projectRoot, layout);
  return {
    projectRoot,
    packagesInfo,
    layout,
    scan: reexportScan({
      projectRoot,
      packagesInfo,
      layout,
      environment,
      entryPatterns: ['src/main.ts'],
    }),
  };
}

describe('the re-export scan of a project', () => {
  it('is nothing when no test reads what an entry re-exports', () => {
    expect(scanned({}).scan).toBeUndefined();
  });

  it('keeps a chain that a test reaches through a star re-export', () => {
    const { scan } = scanned({ 'test/all.test.ts': "export * from '../src/serve';\n" });

    expect(scan?.chains.map(({ node }) => node.name)).toEqual(['serve']);
  });

  it('is the same from Node as from the engine', () => {
    const test = { 'test/serve.test.ts': "import { serve } from '../src/serve';\nserve();\n" };
    const read = (environment?: NodeJS.ProcessEnv) => {
      const { scan, projectRoot } = scanned(test, environment);
      const relative = (file: string) => path.relative(projectRoot, file);
      const keys = (used: ReadonlySet<string> | undefined) => [...(used ?? [])].map(relative);
      return {
        ends: scan?.chains.map(({ node }) => [relative(node.file), node.name]),
        tested: keys(scan?.testUsed),
        production: keys(scan?.productionUsed()),
        surface: keys(scan?.surface()),
      };
    };

    expect(read({ ...process.env, NITPICKER_ENGINE: 'off' })).toEqual(read());
    expect(read().ends).toEqual([['src/serve.ts', 'serve']]);
  });

  it('is answered by the engine, and by Node for a file that does not parse', () => {
    const projectRoot = projectWith({ ...FILES, 'test/broken.test.ts': 'const = ;\n' });
    const layout = resolveLayoutFor({ layout: {} });
    const packagesInfo = loadPackages(projectRoot, layout);
    const asked = {
      projectRoot,
      packagesInfo,
      layout,
      entryFiles: [path.join(projectRoot, 'src/main.ts')],
      publicFiles: () => [],
      walk: codeFilesUnder,
      environment: process.env,
    };

    expect(engineUses(asked)).toBe('ask-node');
    expect(engineUses({ ...asked, walk: () => [] })).toBeUndefined();
  });

  it.each([
    ['nothing re-exported', { 'src/main.ts': 'export const own = 1;\n' }],
    ['nothing a test reads', {}],
    ['a star in a test', { 'test/all.test.ts': "export * from '../src/serve';\n" }],
    [
      'a star in the entry and a renamed pass in a test',
      {
        'src/main.ts': "export * from './serve';\n",
        'test/again.test.ts': "export { serve as again } from '../src/main';\n",
      },
    ],
  ])('finds the same chains in Node and on the engine: %s', (_case, files) => {
    const ends = (environment?: NodeJS.ProcessEnv) => {
      const { scan, projectRoot } = scanned(files, environment);
      return scan?.chains.map(({ node }) => [path.relative(projectRoot, node.file), node.name]);
    };

    expect(ends({ ...process.env, NITPICKER_ENGINE: 'off' })).toEqual(ends());
  });

  it('reads in Node when the engine fails', () => {
    const test = { 'test/serve.test.ts': "import { serve } from '../src/serve';\nserve();\n" };
    const { scan } = scanned(test, { ...process.env, NITPICKER_ENGINE: process.execPath });

    expect(scan?.chains.map(({ node }) => node.name)).toEqual(['serve']);
  });

  it('takes no file as public without entry points or a published package', () => {
    const { projectRoot, packagesInfo, layout } = scanned({});
    const files = [path.join(projectRoot, 'src/main.ts')];

    expect(publicFilesOf({ files, projectRoot, packagesInfo, layout })).toEqual([]);
  });
});
