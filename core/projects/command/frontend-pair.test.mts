import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { frontendPairLayout } from './frontend-pair.mts';

const git = useGitFixtures();
const JAVA = { 'pom.xml': '<project/>', 'src/main/java/A.java': 'class A {}\n' };
const FRONTEND = {
  'package.json': '{"name":"ui"}',
  'frontend/App.tsx': 'export {};\n',
};

function folder(files: Record<string, string>): string {
  const root = git.temporaryRoot('nitpicker-pair-');
  writeFiles(root, files);
  return root;
}

function pairOf(files: Record<string, string>) {
  return frontendPairLayout(folder(files))?.entries;
}

const PAIR = [
  { path: '.', preset: 'java' },
  { path: '.', preset: 'typescript' },
];

describe('a Java build with a frontend in one folder', () => {
  it('is two projects when no config names a preset or projects', () => {
    expect([
      pairOf({ ...JAVA, ...FRONTEND }),
      pairOf({ ...JAVA, ...FRONTEND, 'nitpicker.config.json': '{"disable":[]}' }),
    ]).toEqual([PAIR, PAIR]);
  });

  it('is left alone when the config names a preset or projects, or cannot be read', () => {
    const configs = ['{"preset":"java"}', '{"projects":[]}', '{'];

    expect(
      configs.map((text) => pairOf({ ...JAVA, ...FRONTEND, 'nitpicker.config.json': text })),
    ).toEqual([undefined, undefined, undefined]);
  });

  it('is left alone without a JVM build that has sources', () => {
    const builds = [{}, { 'go.mod': 'module a\n' }, { 'pom.xml': '<project/>' }];

    expect(builds.map((build) => pairOf({ ...build, ...FRONTEND }))).toEqual([
      undefined,
      undefined,
      undefined,
    ]);
  });

  it('pairs a Kotlin build too', () => {
    const kotlin = { 'pom.xml': '<project/>', 'src/main/kotlin/A.kt': 'class A\n' };

    expect(pairOf({ ...kotlin, ...FRONTEND })).toEqual([
      { path: '.', preset: 'kotlin' },
      { path: '.', preset: 'typescript' },
    ]);
  });

  it('is left alone without a frontend folder that holds a script project', () => {
    expect([
      pairOf({ ...JAVA, 'package.json': '{"name":"ui"}' }),
      pairOf({ ...JAVA, 'package.json': '{"name":"ui"}', 'frontend/readme.md': '' }),
    ]).toEqual([undefined, undefined]);
  });
});
