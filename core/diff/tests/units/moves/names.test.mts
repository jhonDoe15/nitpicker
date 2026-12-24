import { describe, expect, it } from 'vitest';
import {
  directoryNamePairs,
  packageMoves,
  qualifiedNameMoves,
  remapBareNames,
} from '../../../comparison/moved-names/qualified-names.mts';
import {
  canonicalSpecifiers,
  stemMoves,
} from '../../../comparison/moved-names/relative-specifiers.mts';
import { mapFolder } from '../../../comparison/moved-names/module-folders.mts';
import { declaredPackage } from '../../../comparison/moved-names/declared/declared-package.mts';
import { declaredMoves } from '../../../comparison/moved-names/declared/declared-moves.mts';

describe('names that a moved source file changes', () => {
  it('has no package for a file at the root', () => {
    expect(packageMoves('A.java', 'B.java')).toStrictEqual(new Map());
  });

  it('gives no name pair for folders that are not identifiers', () => {
    expect(directoryNamePairs('a/my-lib', 'b/my-lib')).toStrictEqual([]);
  });

  it('anchors a top folder on the one place the new path keeps its name', () => {
    expect(qualifiedNameMoves([['app/A.java', 'x/app/A.java']])).toStrictEqual(new Map());
    expect(qualifiedNameMoves([['app/A.java', 'x/app/B.java']])).toStrictEqual(
      new Map([['app.A', 'app.B']]),
    );
  });

  it('gives no short pair when two roots of the new path fit equally well', () => {
    expect(qualifiedNameMoves([['src/shop/A.java', 'src/x/src/y/A.java']])).toStrictEqual(
      new Map([['src.shop.A', 'src.x.src.y.A']]),
    );
  });

  it('renames a bare name in a descriptor and leaves the other names', () => {
    const bare = new Map([['Old', 'shop.New']]);

    expect(remapBareNames('x:run(LOld;LKept;)', bare)).toBe('x:run(Lshop/New;LKept;)');
    expect(remapBareNames('run(LOld;)', new Map())).toBe('run(LOld;)');
  });
});

describe('relative specifiers of moved scripts', () => {
  it('drops a stem that two renames send to different places', () => {
    expect(
      stemMoves([
        ['a.ts', 'x.ts'],
        ['a.js', 'y.js'],
      ]),
    ).toStrictEqual(new Map());
  });

  it('writes an import of its own new folder as a dot', () => {
    const stems = new Map<string, string>();

    expect(
      canonicalSpecifiers("from '../b' and './c'", 'src/a/f.ts', {
        stems,
        newFilePath: 'src/b/f.ts',
      }),
    ).toBe("from '.' and '../a/c'");
  });

  it('leaves a specifier whose target and folder stay', () => {
    const stems = new Map([['other', 'moved']]);

    expect(canonicalSpecifiers("from './c.ts'", 'src/a.ts', { stems })).toBe("from './c.ts'");
  });
});

describe('a folder under a moved folder', () => {
  const folders = new Map([['lib/old', 'lib/new']]);

  it.each([
    ['lib/old/sub', 'lib/new/sub'],
    ['lib/kept', 'lib/kept'],
  ])('maps %s to %s', (folder, mapped) => {
    expect(mapFolder(folder, folders)).toBe(mapped);
  });
});

describe('a declared package behind annotations and marks', () => {
  it.each([
    ['﻿package a.b;', 'a.b'],
    ['package a;\n@interface B {}', 'a'],
    ['@ package a;', ''],
  ])('reads %j as %j', (text, expected) => {
    expect(declaredPackage(text)).toBe(expected);
  });

  it('claims no names for a file that changed language', () => {
    const moves = declaredMoves({
      renames: [['A.java', 'A.kt']],
      baseTexts: new Map([['A.java', 'package a;']]),
      headTexts: new Map([['A.kt', 'package b']]),
    });

    expect(moves.covered).toStrictEqual(new Set());
  });
});
