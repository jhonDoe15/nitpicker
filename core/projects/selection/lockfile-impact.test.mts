import { rmSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { lockfileImpact } from './lockfile-impact.mts';

const git = useGitFixtures();

function npm(version: string): string {
  return JSON.stringify({ packages: { 'node_modules/lodash': { version } } });
}

function uv(version: string): string {
  return `[[package]]\nname = "api"\nversion = "1"\ndependencies = [{ name = "x" }]
\n[[package]]\nname = "x"\nversion = "${version}"\n`;
}

function impactOfEdit(
  base: Record<string, string>,
  { file, text, preset = 'typescript' }: { file: string; text: string; preset?: string },
) {
  const { root, baseSha } = git.createGitRepository(base, { prefix: 'nitpicker-impact-' });
  writeFiles(root, { [file]: text });
  const project = { path: '.', preset, absolute: root };
  return lockfileImpact({ repositoryRoot: root, mergeBaseSha: baseSha, projects: [project] })(file);
}

const WEB = { 'package.json': '{"dependencies":{"lodash":"^4"}}' };

describe('what a lockfile change reaches', () => {
  it('names the changed package a project depends on', () => {
    const impact = impactOfEdit(
      { ...WEB, 'package-lock.json': npm('1.0.0') },
      { file: 'package-lock.json', text: npm('2.0.0') },
    );

    expect(impact).toEqual(new Map([['.', 'package-lock.json: lodash 1.0.0 -> 2.0.0']]));
  });

  it('follows a python project from its own name', () => {
    const impact = impactOfEdit(
      { 'pyproject.toml': '[project]\nname = "API"\n', 'uv.lock': uv('1') },
      { file: 'uv.lock', text: uv('2'), preset: 'python' },
    );

    expect(impact).toEqual(new Map([['.', 'uv.lock: x 1 -> 2']]));
  });

  it('reaches nothing in a python project the lock does not list', () => {
    const impact = impactOfEdit(
      { 'pyproject.toml': '[project]\nname = "other"\n', 'uv.lock': uv('1') },
      { file: 'uv.lock', text: uv('2'), preset: 'python' },
    );

    expect(impact).toStrictEqual(new Map());
  });

  it('cannot tell when a project does not say what it needs', () => {
    const edits = [
      impactOfEdit(
        { 'pyproject.toml': '', 'uv.lock': uv('1') },
        { file: 'uv.lock', text: uv('2'), preset: 'python' },
      ),
      impactOfEdit(
        { 'package-lock.json': npm('1') },
        { file: 'package-lock.json', text: npm('2') },
      ),
      impactOfEdit(
        { ...WEB, 'package-lock.json': npm('1') },
        { file: 'package-lock.json', text: `${npm('1')}\n` },
      ),
    ];

    expect(edits).toEqual([undefined, undefined, undefined]);
  });

  it('cannot tell for a file that is new or other than a lockfile', () => {
    expect([
      impactOfEdit(WEB, { file: 'package-lock.json', text: npm('1') }),
      impactOfEdit(WEB, { file: 'package.json', text: '{}' }),
    ]).toEqual([undefined, undefined]);
  });

  it('cannot tell for a lockfile that was removed', () => {
    const { root, baseSha } = git.createGitRepository({ 'web/yarn.lock': '' });
    rmSync(path.join(root, 'web', 'yarn.lock'));
    const impact = lockfileImpact({ repositoryRoot: root, mergeBaseSha: baseSha, projects: [] });

    expect(impact(path.posix.join('web', 'yarn.lock'))).toBeUndefined();
  });

  it('compares catalog entries with the build files that use them', () => {
    const file = 'gradle/libs.versions.toml';
    const catalog = (version: string) => `[versions]\nv = "${version}"
[libraries]\nc-d = { module = "a:b", version.ref = "v" }\nplain = "a:c:1"
[bundles]\nall = ["c-d"]\nodd = "x"\n`;
    const impact = impactOfEdit(
      { 'build.gradle': 'libs.bundles.all', [file]: catalog('1') },
      { file, text: catalog('2') },
    );

    expect(impact).toEqual(new Map([['.', 'libs.versions.toml: libs.bundles.all']]));
  });
});
