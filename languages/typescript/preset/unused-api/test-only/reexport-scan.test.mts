import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { resolveLayoutFor } from '../../layout.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { loadPackages } from '../workspace/packages.mts';
import { publicFilesOf, reexportScan } from './reexported-exports.mts';

const { projectWith } = useTemporaryProjects('nitpicker-reexport-scan-', { resolveSymlinks: true });

const FILES = {
  'package.json': '{"name":"app","private":true}',
  'src/main.ts': "export { serve } from './serve';\n",
  'src/serve.ts': 'export function serve() {}\n',
};

function scanned(test: Record<string, string>) {
  const projectRoot = projectWith({ ...FILES, ...test });
  const layout = resolveLayoutFor({ layout: {} });
  const packagesInfo = loadPackages(projectRoot, layout);
  return {
    projectRoot,
    packagesInfo,
    layout,
    scan: reexportScan({ projectRoot, packagesInfo, layout, entryPatterns: ['src/main.ts'] }),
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

  it('takes no file as public without entry points or a published package', () => {
    const { projectRoot, packagesInfo, layout } = scanned({});
    const files = [path.join(projectRoot, 'src/main.ts')];

    expect(publicFilesOf({ files, projectRoot, packagesInfo, layout })).toEqual([]);
  });
});
