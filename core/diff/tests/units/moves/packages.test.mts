import { describe, expect, it } from 'vitest';
import { movedPackages } from '../../../comparison/moved-names/packages/moved-packages.mts';
import { declaredPackageMoves } from '../../../comparison/moved-names/packages/declared-package-moves.mts';

const files = (folder: string) => [`${folder}/A.ts`, `${folder}/B.ts`];

const movesOf = (folder: string, destination: string) =>
  files(folder).map((file): [string, string] => [file, file.replace(folder, destination)]);

describe('packages that moved as folders', () => {
  it('moves nothing when a file of the folder was not renamed', () => {
    const renames = new Map(movesOf('p/old', 'p/new').slice(0, 1));

    expect(
      movedPackages({ baseFiles: files('p/old'), headFiles: ['p/new/A.ts'], renames }),
    ).toStrictEqual(new Map());
  });

  it('claims no short name while another folder of that name stays', () => {
    const renames = new Map(movesOf('p/old', 'p/new'));
    const baseFiles = [...files('p/old'), ...files('q/old')];
    const headFiles = [...files('p/new'), ...files('q/old')];

    expect(movedPackages({ baseFiles, headFiles, renames })).toStrictEqual(
      new Map([['p.old', 'p.new']]),
    );
  });

  it('claims no short name that two folders send to different places', () => {
    const renames = new Map([...movesOf('p/old', 'p/one'), ...movesOf('q/old', 'q/two')]);
    const baseFiles = [...files('p/old'), ...files('q/old')];
    const headFiles = [...files('p/one'), ...files('q/two')];

    expect(movedPackages({ baseFiles, headFiles, renames })).toStrictEqual(
      new Map([
        ['p.old', 'p.one'],
        ['q.old', 'q.two'],
      ]),
    );
  });
});

describe('packages that moved by what their files declare', () => {
  it('claims nothing for files in the default package', () => {
    const declared = {
      base: new Map([
        ['A.java', ''],
        ['B.java', ''],
      ]),
      head: new Map([
        ['x/A.java', 'x'],
        ['x/B.java', 'x'],
      ]),
    };
    const renames = new Map([
      ['A.java', 'x/A.java'],
      ['B.java', 'x/B.java'],
    ]);

    expect(declaredPackageMoves({ renames, declared })).toStrictEqual(new Map());
  });
});
