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

  it('names a file outside the project root by its base name', () => {
    const root = projectWith({ 'src/a.ts': '' });

    expect(
      settingsOf(
        { 'nitpicker/file-name-casing': ['error', { casing: 'snake_case' }] },
        root,
        '../outside/DEMO.ts',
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

  it('gives no names for a script the published package leaves out', () => {
    const root = projectWith({
      'package.json': JSON.stringify({ files: ['dist'], devDependencies: { vitest: '1' } }),
      'scripts/seed.ts': '',
    });

    expect(settingsOf(DEV, root, 'scripts/seed.ts')).toEqual([]);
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

  it('gives the boundary guard the validation libraries the file accepts', () => {
    const root = projectWith({ 'src/a.ts': '' });
    const rule = { 'nitpicker/no-handwritten-boundary-guard': ['error', { jsdoc: true }] };
    const settings = settingsOf(rule, root, 'src/a.ts');
    const libraries: unknown = JSON.parse(
      settings
        .find((setting) => setting.includes('.libraries='))
        ?.split('=')
        .slice(1)
        .join('=') ?? '',
    );

    expect(settings.slice(0, 4)).toEqual([
      'no-handwritten-boundary-guard.jsdoc=true',
      'no-handwritten-boundary-guard.phrase=a zod schema',
      'no-handwritten-boundary-guard.example=schema.parse or schema.safeParse',
      'no-handwritten-boundary-guard.call=schema.safeParse',
    ]);
    const parsers = ['parse', 'safeParse', 'parseAsync', 'safeParseAsync'];
    expect(libraries).toEqual([
      {
        id: 'zod',
        packages: ['zod'],
        phrase: 'a zod schema',
        example: 'schema.parse or schema.safeParse',
        call: 'schema.safeParse',
        callable: false,
        anyReceiver: parsers,
        namespace: parsers,
        derivedReceiver: [],
        factories: [],
        imported: [],
        transform: [],
      },
    ]);
  });

  it('tells the state and environment rules whether the file is a composition root', () => {
    const root = projectWith({ 'src/main.ts': '', 'src/a.ts': '' });
    const rules = {
      'nitpicker/no-module-level-mutable-state': ['error', { compositionRootPattern: 'wiring' }],
      'nitpicker/no-undefined-only-env-check': 'error',
    };

    expect(settingsOf(rules, root, 'src/main.ts')).toEqual([
      'no-module-level-mutable-state.composition-root=true',
      'no-undefined-only-env-check.composition-root=true',
    ]);
    expect(settingsOf(rules, root, 'src/a.ts')).toEqual([
      'no-module-level-mutable-state.composition-root=false',
      'no-undefined-only-env-check.composition-root=false',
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

  it('passes the loggers the policy lists for the file on', () => {
    const root = projectWith({
      'policy.json': JSON.stringify({ libraries: { logger: ['pino', 'winston'] } }),
      'src/a.ts': '',
    });
    const rules = {
      'nitpicker/no-dropped-log-arguments': 'error',
      'nitpicker/no-interpolated-log-message': 'error',
    };
    const settings = engineSettings({
      rules,
      filename: path.join(root, 'src/a.ts'),
      chosen: new Set(Object.keys(rules)),
      project: { root, environment: { NITPICKER_POLICY: path.join(root, 'policy.json') } },
    });

    expect(settings).toEqual([
      'no-dropped-log-arguments.loggers=["pino","winston"]',
      'no-interpolated-log-message.loggers=["pino","winston"]',
    ]);
    expect(settingsOf(rules, root, 'src/a.ts')).toEqual([
      'no-dropped-log-arguments.loggers=[]',
      'no-interpolated-log-message.loggers=[]',
    ]);
  });
});
