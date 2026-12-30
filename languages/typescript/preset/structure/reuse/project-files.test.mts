import { describe, expect, it } from 'vitest';
import { resolveLayout } from '../../layout.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { productionFacts, svgFiles } from './project-files.mts';

const { projectWith } = useTemporaryProjects('nitpicker-reuse-files-');

function packageRoots(files: Record<string, string>, sourceRoots: string[]) {
  const facts = productionFacts(projectWith(files), {
    layout: resolveLayout({ sourceRoots }),
    moduleOf: (specifier) => specifier,
    environment: {},
    form: 'compact',
  });
  return facts.map(({ path: file, packageRoot }) => [file, packageRoot]);
}

describe('the production files the reuse checks read', () => {
  it.each([
    ['the manifest beside a root file', { 'package.json': '{}' }, ['.'], ''],
    ['the project root when nothing has a manifest', {}, ['.'], ''],
    ['the source root when nothing has a manifest', {}, ['src'], 'src'],
  ])('takes as package root %s', (_name, manifest, sourceRoots, expected) => {
    const file = sourceRoots[0] === '.' ? 'a.ts' : 'src/a.ts';

    expect(packageRoots({ ...manifest, [file]: 'export const a = 1;\n' }, sourceRoots)).toEqual([
      [file, expected],
    ]);
  });

  it('gives no size to an SVG file without an svg tag', () => {
    const root = projectWith({ 'src/a.svg': '<?xml version="1.0"?>\n' });

    expect(svgFiles(root, resolveLayout({ sourceRoots: ['src'] }))).toEqual([
      { path: 'src/a.svg', size: { width: undefined, height: undefined } },
    ]);
  });
});
