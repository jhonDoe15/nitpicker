import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { engineSettings } from '../engine-requests.mts';

const { temporaryRoot } = useGitFixtures();

function settingsOf(
  rules: Readonly<Record<string, unknown>>,
  root: string,
  file: string,
): string[] {
  return engineSettings({
    rules,
    filename: path.join(root, file),
    chosen: new Set(Object.keys(rules)),
    project: { root, environment: {} },
  });
}

function projectWith(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-module-facts-');
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

const DEV = { 'nitpicker/no-dev-dependency-in-production': 'error' };

describe('facts of the module and naming rules', () => {
  it('passes the comment options on', () => {
    const root = projectWith({ 'src/a.js': '' });

    expect(
      settingsOf(
        { 'nitpicker/no-comments': ['error', { jsdocTypes: true, suppressionsOnly: true }] },
        root,
        'src/a.js',
      ),
    ).toEqual([
      'no-comments.jsdoc-types=true',
      'no-comments.suppressions-only=true',
      'no-comments.validation=zod',
    ]);
  });

  it('gives the folder casing when most files of the folder share one', () => {
    const root = projectWith({
      'src/oneName.ts': '',
      'src/twoName.ts': '',
      'src/threeName.ts': '',
      'src/some-name.ts': '',
    });
    const rule = 'nitpicker/file-name-casing';

    expect(
      settingsOf({ [rule]: ['error', { casing: 'snake_case' }] }, root, 'src/some-name.ts'),
    ).toEqual([
      'file-name-casing.casing=camelCase',
      'file-name-casing.folder=true',
      'file-name-casing.generated=false',
    ]);
    expect(
      settingsOf(
        { [rule]: ['error', { casing: 'snake_case', pinned: true }] },
        root,
        'src/some-name.ts',
      ),
    ).toEqual([
      'file-name-casing.casing=snake_case',
      'file-name-casing.folder=false',
      'file-name-casing.generated=false',
    ]);
  });

  it('lists the packages the nearest manifest has only as development dependencies', () => {
    const root = projectWith({
      'package.json': JSON.stringify({
        main: 'index.js',
        dependencies: { react: '1', both: '1' },
        devDependencies: { vitest: '1', both: '1' },
      }),
      'src/a.ts': '',
    });

    expect(settingsOf(DEV, root, 'src/a.ts')).toEqual([
      'no-dev-dependency-in-production.dev-only=["vitest"]',
      expect.stringMatching(
        /^no-dev-dependency-in-production\.hint=If this is intended, add .*src\/a\.ts/u,
      ),
    ]);
    expect(settingsOf(DEV, root, 'src/a.stories.tsx')).toEqual([]);
  });

  it('names a manifest that is not a JSON object and skips bundled apps', () => {
    const broken = projectWith({ 'package.json': '[1]', 'src/a.ts': '' });
    const bundled = projectWith({
      'package.json': JSON.stringify({ devDependencies: { vite: '1' } }),
      'vite.config.ts': '',
      'src/a.ts': '',
    });

    expect(settingsOf(DEV, broken, 'src/a.ts')).toEqual([
      'no-dev-dependency-in-production.unreadable=package.json',
    ]);
    expect(settingsOf(DEV, bundled, 'src/a.ts')).toEqual([]);
  });
});
