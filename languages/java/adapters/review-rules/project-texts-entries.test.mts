import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { readProjectTexts } from './project-texts.mts';
import { declarationsByEngine, readDeclarations } from './source-declarations.mts';

const { temporaryRoot } = useGitFixtures();

function project(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('project-texts-entries-');
  writeFiles(root, files);
  return root;
}

describe('the texts of a project', () => {
  it('leaves out a binary file and a module that is not there', () => {
    const root = project({ 'data.dat': 'a\0b', 'run.sh': 'java shop.Main\n' });
    const absent = {
      qualifier: 'absent',
      sourceRoots: [],
      kotlinSourceRoots: [],
      resourceRoots: [],
    };

    expect(readProjectTexts(root, [absent])).toEqual([
      { file: 'run.sh', named: 'java shop.Main\n' },
    ]);
  });
});

describe('the declarations of the source roots', () => {
  it('keeps the first of two classes with one name', () => {
    const root = project({
      'a/Twice.java': 'class Twice { }\n',
      'b/Twice.java': '\nclass Twice { }\n',
    });

    expect([...readDeclarations(root, ['a', 'b'])]).toEqual([
      ['Twice', { line: 1, entryPoint: false, file: 'a/Twice.java' }],
    ]);
  });

  it('reads the body of a class that is not closed to the end of the file', () => {
    const root = project({ 'a/Open.java': 'class Open { static void main(String[] args) {' });

    expect(readDeclarations(root, ['a']).get('Open')?.entryPoint).toBe(true);
  });
});

describe('the declarations read by the engine', () => {
  it.skipIf(findEngine(process.env) === undefined)('are those Node reads', () => {
    const root = project({
      'src/main/java/shop/App.java': [
        'package shop;',
        '// class Hidden {}',
        'public record App(String name) {',
        '  public static final void main(String... args) { String text = "class Quoted {"; }',
        '}',
        'interface Other { class Inner {} }',
      ].join('\n'),
      'src/main/java/shop/Plain.java': '\uFEFFpackage shop;\nenum Plain { A }\n',
    });
    const roots = ['src/main/java'];

    const answered = declarationsByEngine(root, roots);
    const read = readDeclarations(root, roots, answered);

    expect(answered.has(path.join(root, 'src/main/java/shop/App.java'))).toBe(true);
    expect(read).toEqual(readDeclarations(root, roots, new Map()));
    expect([...read.keys()]).toEqual(['shop.App', 'shop.Other', 'shop.Plain']);
  });
});
