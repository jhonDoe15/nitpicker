import { describe, expect, it } from 'vitest';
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
});
