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

  it('passes the jsdoc option of the API-shape and boundary rules on', () => {
    const root = projectWith({ 'src/a.ts': '' });
    const rules = {
      'nitpicker/no-tri-state-boolean': ['error', { jsdoc: true }],
      'nitpicker/no-compatibility-shim': 'error',
    };

    expect(settingsOf(rules, root, 'src/a.ts')).toEqual([
      'no-tri-state-boolean.jsdoc=true',
      'no-compatibility-shim.jsdoc=false',
    ]);
  });

  it('passes the source roots and the React flag of the main folder rule on', () => {
    const root = projectWith({ 'app/main/x.ts': '' });
    const rule = 'nitpicker/no-unknown-main-folder';

    expect(
      settingsOf(
        { [rule]: ['error', { sourceRoots: ['app'], react: true }] },
        root,
        'app/main/x.ts',
      ),
    ).toEqual(['no-unknown-main-folder.source-roots=["app"]', 'no-unknown-main-folder.react=true']);
    expect(settingsOf({ [rule]: 'error' }, root, 'app/main/x.ts')).toEqual([
      'no-unknown-main-folder.source-roots=null',
      'no-unknown-main-folder.react=false',
    ]);
  });
});
