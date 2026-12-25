import { describe, expect, it } from 'vitest';
import { resolveLayout } from '../../../../preset/layout.mts';
import { loadedByName } from './loaded-by-name.mts';
import { deadCodeIn } from '../entries/test-support/dead-code-project.mts';

const MANIFEST = JSON.stringify({
  name: 'sample',
  type: 'module',
  main: 'src/main.ts',
  devDependencies: { 'left-pad': '1', 'right-pad': '1' },
});
const UNUSED = [
  'unused-dependency package.json left-pad',
  'unused-dependency package.json right-pad',
];
const LOADER =
  'export const load = async (name: string): Promise<unknown> => await import(name);\n';

function unusedIn(files: Readonly<Record<string, string>>): Promise<string[]> {
  return deadCodeIn({ 'package.json': MANIFEST, 'src/load.ts': LOADER, ...files }, '.', [
    'unused-dependency',
  ]);
}

describe('unused-dependency', () => {
  it('leaves out a package that code loads by name, and keeps the others', async () => {
    const main =
      "import { load } from './load.ts';\nconst PADS = { left: 'left-pad' };\nconsole.log(await load(PADS.left));\n";

    expect(await unusedIn({ 'src/main.ts': main })).toEqual([UNUSED[1]]);
  });

  it('keeps a package whose name is only listed or printed', async () => {
    const main =
      "import { load } from './load.ts';\nconst PADS = ['left-pad', 'right-pad'];\nconsole.log(PADS, load.name);\n";

    expect(await unusedIn({ 'src/main.ts': main })).toEqual(UNUSED);
  });

  it('keeps a package that only an unused file loads', async () => {
    const orphan = "import { load } from './load.ts';\nawait load('left-pad');\n";

    expect(await unusedIn({ 'src/main.ts': '', 'src/orphan.ts': orphan })).toEqual(UNUSED);
  });

  it('keeps a package of a workspace when only another workspace loads it', async () => {
    const workspace = (name: string) =>
      JSON.stringify({ name, main: 'src/main.ts', devDependencies: { 'left-pad': '1' } });
    const files = {
      'package.json': JSON.stringify({ name: 'sample', workspaces: ['packages/*'] }),
      'packages/a/package.json': workspace('a'),
      'packages/a/src/main.ts': "const PADS = ['left-pad'];\nawait import(PADS[0] ?? '');\n",
      'packages/b/package.json': workspace('b'),
      'packages/b/src/main.ts': 'console.log(1);\n',
    };

    expect(await deadCodeIn(files, '.', ['unused-dependency'])).toEqual([
      'unused-dependency packages/b/package.json left-pad',
    ]);
  });

  it('is kept when the search for loaded packages did not run', () => {
    const project = { projectRoot: '.', environment: { NITPICKER_ENGINE: 'off' } };
    const isLoaded = loadedByName(project, resolveLayout(), new Set());

    expect(isLoaded({ rule: 'unused-dependency', symbol: 'knip', path: 'package.json' })).toBe(
      false,
    );
  });
});
