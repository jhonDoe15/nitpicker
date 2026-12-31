import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { movedPackages } from '../../comparison/moved-names/packages/moved-packages.mts';
import { commit, fixtureGit } from '../test-support/git-repository.mts';
import { writeFiles, type FileMap } from '../test-support/fixture-files.mts';
import { treeEntries } from '../../comparison/moved-names/declared/git-sources.mts';
import { readProjectMoves, resolveBaseProjectPath } from './project-moves.mts';

function filesAt(repositoryRoot: string, sha: string, scope = ''): string[] {
  return [...treeEntries({ repositoryRoot, sha, scope }).keys()];
}

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function repository(files: FileMap): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-moves-')));
  roots.push(root);
  fixtureGit(root, ['init', '-q', '--initial-branch=main']);
  writeFiles(root, files);
  commit(root, 'base');
  return root;
}

function revisions(root: string): [string, string] {
  const [mergeBaseSha = '', headSha = ''] = fixtureGit(root, ['rev-parse', 'HEAD~1', 'HEAD'])
    .trim()
    .split('\n');
  return [mergeBaseSha, headSha];
}

function BODY(name: string): string {
  return `package shop;\n\npublic class ${name} {\n  int total() {\n    return 1;\n  }\n}\n`;
}

describe('the folder a project had on the base', () => {
  it.each(['Cargo.toml', 'pyproject.toml', 'go.mod', 'pom.xml', 'build.gradle.kts'])(
    'follows the %s that moved with it',
    (marker) => {
      const root = repository({ [`crates/a/${marker}`]: 'name = "a"\nversion = "0.1.0"\n' });
      fixtureGit(root, ['mv', 'crates', 'libs']);
      commit(root, 'move');
      const [mergeBaseSha, headSha] = revisions(root);

      expect(
        resolveBaseProjectPath({
          repositoryRoot: root,
          mergeBaseSha,
          headSha,
          projectRelativePath: 'libs/a',
        }),
      ).toBe('crates/a');
    },
  );
});

describe('the base files and the packages that moved', () => {
  it('lists the base files of the project and finds the package that moved as a whole', () => {
    const root = repository({
      'app/src/main/java/shop/service/Audit.java': BODY('Audit'),
      'app/src/main/java/shop/service/Request.java': BODY('Request'),
      'app/src/main/java/shop/web/Page.java': BODY('Page'),
      'other/Readme.md': 'text\n',
    });
    fixtureGit(root, ['mv', 'app/src/main/java/shop/service', 'app/src/main/java/shop/audit']);
    commit(root, 'move');
    const [mergeBaseSha, headSha] = revisions(root);
    const options = { repositoryRoot: root, mergeBaseSha, headSha, projectRelativePath: 'app' };

    const baseFiles = filesAt(root, mergeBaseSha, 'app');
    const { files } = readProjectMoves(options);

    expect(baseFiles.toSorted()).toEqual([
      'src/main/java/shop/service/Audit.java',
      'src/main/java/shop/service/Request.java',
      'src/main/java/shop/web/Page.java',
    ]);
    const headFiles = filesAt(root, headSha, 'app');
    expect(movedPackages({ baseFiles, headFiles, renames: files }).get('shop.service')).toBe(
      'shop.audit',
    );
  });

  it('keeps a package that left a file behind', () => {
    const root = repository({
      'src/main/java/shop/service/Audit.java': BODY('Audit'),
      'src/main/java/shop/service/Stays.java': BODY('Stays'),
    });
    fixtureGit(root, [
      'mv',
      'src/main/java/shop/service/Audit.java',
      'src/main/java/shop/Audit.java',
    ]);
    commit(root, 'move one file');
    const [mergeBaseSha, headSha] = revisions(root);
    const options = { repositoryRoot: root, mergeBaseSha, headSha, projectRelativePath: '.' };

    const { files } = readProjectMoves(options);

    expect(
      movedPackages({
        baseFiles: filesAt(root, mergeBaseSha),
        headFiles: filesAt(root, headSha),
        renames: files,
      }).has('shop.service'),
    ).toBe(false);
  });
});

describe('a project in a repository git cannot start in', () => {
  it('fails instead of reading as a moved project', () => {
    const folder = path.join(repository({ 'a.txt': 'a\n' }), 'missing');

    expect(() =>
      resolveBaseProjectPath({
        repositoryRoot: folder,
        mergeBaseSha: 'HEAD',
        headSha: 'HEAD',
        projectRelativePath: 'app',
        changes: {
          renames: [],
          added: new Set(),
          deleted: new Set(),
          touched: new Set(['app/package.json']),
        },
      }),
    ).toThrow('ENOENT');
  });
});
