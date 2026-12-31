import { afterEach, describe, expect, it, vi } from 'vitest';
import { tracedGit } from '../../../projects/run/test-support/git-trace.mts';
import { type FileMap, writeFiles } from '../../git/test-support/fixture-files.mts';
import { commit, fixtureGit, useGitFixtures } from '../../git/test-support/git-repository.mts';
import { readSnapshotLayout, type SnapshotLayout } from './layout.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const TEST_TEXT = "it('works', () => {});\n";

function repository(): { readonly root: string; readonly baseSha: string } {
  return createGitRepository({
    'app/package.json': '{"name":"app"}\n',
    'app/index.ts': 'export const a = 1;\n',
    'app/index.test.ts': TEST_TEXT,
    'app-tools/package.json': '{"name":"tools","private":true,"version":"1.0.0"}\n',
    'app-tools/index.ts': 'export const tool = 1;\n',
    'quiet/package.json': '{"name":"quiet"}\n',
    'quiet/index.ts': 'export const quiet = 1;\n',
  });
}

function change(root: string, files: FileMap): void {
  writeFiles(root, files);
  commit(root, 'change');
}

function layoutOf(root: string, baseSha: string, projectRelativePath: string): SnapshotLayout {
  const headSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
  return readSnapshotLayout(
    { repositoryRoot: root, projectRelativePath },
    { mergeBaseSha: baseSha, headSha },
  );
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the layout of a project', () => {
  it('asks git once for all projects of a process that did not change', () => {
    const { root, baseSha } = repository();
    change(root, { 'app-tools/index.ts': 'export const tool = 2;\n' });
    const questions = tracedGit(temporaryRoot, /built-in: git (?:diff|cat-file)/u);

    const layouts = ['app', 'quiet'].map((project) => layoutOf(root, baseSha, project));

    expect(questions()).toHaveLength(1);
    expect(layouts.map(({ touchedPaths }) => touchedPaths.size)).toEqual([0, 0]);
    expect(layouts.map(({ touchedCode }) => touchedCode.changedLines.size)).toEqual([0, 0]);
  });

  it('reads the lines and removed tests of a project that changed', () => {
    const { root, baseSha } = repository();
    change(root, { 'app/index.ts': 'export const a = 2;\n', 'app/index.test.ts': '\n' });

    const { touchedCode, baseProjectRelativePath } = layoutOf(root, baseSha, 'app');

    expect(baseProjectRelativePath).toBe('app');
    expect(touchedCode.changedLines.has('index.ts')).toBe(true);
    expect(touchedCode.testsRemoved).toBe(true);
  });

  it('keeps the changes of one range apart from those of another', () => {
    const { root, baseSha } = repository();
    change(root, { 'app/index.ts': 'export const a = 2;\n' });
    const middleSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
    const first = layoutOf(root, baseSha, 'app');
    change(root, { 'quiet/index.ts': 'export const quiet = 2;\n' });

    const [wider, narrower] = [baseSha, middleSha].map((from) => layoutOf(root, from, 'app'));

    expect([...first.touchedPaths]).toEqual(['index.ts']);
    expect([...(wider?.touchedPaths ?? [])]).toEqual(['index.ts']);
    expect(narrower?.touchedPaths.size).toBe(0);
    expect([...layoutOf(root, middleSha, 'quiet').touchedPaths]).toEqual(['index.ts']);
  });

  it('finds the base folder of a project that moved', () => {
    const { root, baseSha } = repository();
    fixtureGit(root, ['mv', 'app-tools', 'tools']);
    commit(root, 'move');

    const { moves, baseProjectRelativePath } = layoutOf(root, baseSha, 'tools');

    expect(baseProjectRelativePath).toBe('app-tools');
    expect(moves.files.get('index.ts')).toBe('index.ts');
  });

  it('reads the changed lines of a repository that is one project', () => {
    const { root, baseSha } = repository();
    change(root, { 'app/index.ts': 'export const a = 2;\n' });

    const { touchedCode } = layoutOf(root, baseSha, '.');

    expect([...touchedCode.changedLines.keys()]).toEqual(['app/index.ts']);
  });
});
