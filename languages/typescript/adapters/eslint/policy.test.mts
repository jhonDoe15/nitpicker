import {
  lstatSync,
  mkdirSync,
  readFileSync,
  readlinkSync,
  realpathSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { realDirectoryMaker } from '../test-support/temporary-roots.mts';
import { fieldOf, fieldsOf, parseJson } from '../../../../shared/values/readers.mts';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { parseArguments } from './arguments.mts';
import {
  installPolicyFiles,
  linkDependencies,
  removeDependencyLinks,
  restorePolicyFiles,
} from './policy.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

function roots() {
  const dependencyRoot = temporaryDirectory('nitpicker-dependencies-');
  const project = temporaryDirectory('nitpicker-policy-project-');
  return { dependencyRoot, project, link: path.join(project, 'node_modules') };
}

describe('the TypeScript config typescript-eslint reads', () => {
  it('leaves out an option only TypeScript 7 knows', () => {
    const projectRoot = temporaryDirectory('nitpicker-policy-config-');
    writeFileSync(
      path.join(projectRoot, 'tsconfig.json'),
      '{ "compilerOptions": { "checkers": 4, "jsxImportSource": "kept" } }',
    );
    const installed = installPolicyFiles({
      policyFiles: ['languages/typescript/preset/defaults/tsconfig.quality.json'],
      policyRoot: PACKAGE_ROOT,
      projectRoot,
      projectRootFiles: false,
    });

    const text = installed.map(({ targetPath }) => readFileSync(targetPath, 'utf8')).join('');
    restorePolicyFiles(installed);

    const compilerOptions = fieldsOf(fieldOf(parseJson(text), 'compilerOptions'));
    expect(compilerOptions['jsxImportSource']).toBe('kept');
    expect(Object.keys(compilerOptions)).not.toContain('checkers');
  });
});

describe('the root files of the lint project', () => {
  function installedFiles(projectRootFiles: boolean): unknown {
    const projectRoot = temporaryDirectory('nitpicker-policy-files-');
    writeFileSync(path.join(projectRoot, 'tsconfig.json'), '{ "include": ["**/*.ts"] }');
    mkdirSync(path.join(projectRoot, 'outside'));
    writeFileSync(path.join(projectRoot, 'outside', 'a.ts'), 'export const a = 1;\n');
    const installed = installPolicyFiles({
      policyFiles: ['languages/typescript/preset/defaults/tsconfig.quality.json'],
      policyRoot: PACKAGE_ROOT,
      projectRoot,
      projectRootFiles,
    });
    const text = installed.map(({ targetPath }) => readFileSync(targetPath, 'utf8')).join('');
    restorePolicyFiles(installed);
    return fieldOf(parseJson(text), 'files');
  }

  it('are those of the project tsconfig when a type check runs beside the lint', () => {
    expect(installedFiles(true)).toEqual(['./outside/a.ts']);
  });

  it('are left to the quality config otherwise', () => {
    expect(installedFiles(false)).toBeUndefined();
  });
});

describe('a policy file the project layout does not change', () => {
  it('is installed with the text it has in the policy', () => {
    const policyRoot = temporaryDirectory('nitpicker-plain-policy-');
    const projectRoot = temporaryDirectory('nitpicker-plain-project-');
    writeFileSync(path.join(policyRoot, 'rules.txt'), 'as written\n');

    const installed = installPolicyFiles({
      policyFiles: ['rules.txt'],
      policyRoot,
      projectRoot,
      projectRootFiles: false,
    });
    const written = installed.map(({ targetPath }) => [
      targetPath,
      readFileSync(targetPath, 'utf8'),
    ]);
    restorePolicyFiles(installed);

    expect(written).toEqual([
      [path.join(projectRoot, '.nitpicker-diff-policy-0.txt'), 'as written\n'],
    ]);
  });
});

describe('linking the dependencies of the analyzers', () => {
  it('links a root once and removes only that link', () => {
    const { dependencyRoot, project, link } = roots();

    const linked = linkDependencies({ dependencyRoot, roots: [project, project] });

    expect(linked).toEqual([{ linkPath: link, dependencyRoot }]);
    expect(readlinkSync(link)).toBe(dependencyRoot);
    removeDependencyLinks(linked);
    expect(() => lstatSync(link)).toThrow(/^ENOENT/u);
  });

  it.each([
    [
      'a prepared folder',
      (link: string) => {
        mkdirSync(link);
      },
    ],
    [
      'the expected link',
      (link: string, target: string) => {
        symlinkSync(target, link);
      },
    ],
  ])('leaves %s in place', (_name, prepare) => {
    const { dependencyRoot, project, link } = roots();
    prepare(link, dependencyRoot);

    expect(linkDependencies({ dependencyRoot, roots: [project] })).toEqual([]);
  });

  it.each([
    [
      'a file',
      (link: string) => {
        writeFileSync(link, '');
      },
    ],
    [
      'a link elsewhere',
      (link: string) => {
        symlinkSync(path.dirname(link), link);
      },
    ],
  ])('refuses to replace %s and takes back what it linked', (_name, prepare) => {
    const { dependencyRoot, project, link } = roots();
    const first = temporaryDirectory('nitpicker-policy-first-');
    prepare(link);

    expect(() => linkDependencies({ dependencyRoot, roots: [first, project] })).toThrow(
      new Error(`Refusing to replace existing dependencies at ${link}`),
    );
    expect(() => lstatSync(path.join(first, 'node_modules'))).toThrow(/^ENOENT/u);
  });
});

describe('parseArguments', () => {
  it('accepts reusable head checkouts under XDG_CACHE_HOME and resolves optional flags', () => {
    const cache = temporaryDirectory('nitpicker-eslint-cache-');
    const reusable = path.join(
      cache,
      'nitpicker',
      'head-checkouts',
      '0123456789abcdef',
      'nitpicker-diff-head',
      'head',
    );
    mkdirSync(reusable, { recursive: true });
    const live = temporaryDirectory('nitpicker-eslint-live-');
    const eslintCli = path.join(PACKAGE_ROOT, 'node_modules', 'eslint', 'bin', 'eslint.js');

    const withPackagePolicy = parseArguments(
      [
        '--analyzer-name',
        'eslint-lint',
        '--project-root',
        reusable,
        '--policy-root',
        PACKAGE_ROOT,
        '--tool-root',
        PACKAGE_ROOT,
        '--config',
        'eslint.config.mjs',
        '--pattern',
        'src/**/*.ts',
      ],
      { XDG_CACHE_HOME: cache },
    );

    expect(withPackagePolicy.projectRoot).toBe(realpathSync(reusable));
    expect(withPackagePolicy.policyRoot).toBe(PACKAGE_ROOT);
    expect(withPackagePolicy.liveProjectRoot).toBe(PACKAGE_ROOT);
    expect(withPackagePolicy.eslintCliPath).toBeUndefined();

    const withSnapshotPolicy = parseArguments(
      [
        '--analyzer-name',
        'eslint-lint',
        '--project-root',
        reusable,
        '--policy-root',
        reusable,
        '--live-project-root',
        live,
        '--tool-root',
        PACKAGE_ROOT,
        '--config',
        'eslint.config.mjs',
        '--timeout-ms',
        '30000',
        '--eslint-cli',
        eslintCli,
        '--environment',
        'NODE_ENV=test',
        '--policy-file',
        'tsconfig.json',
        '--pattern',
        'src/**/*.ts',
      ],
      { XDG_CACHE_HOME: cache },
    );

    expect(withSnapshotPolicy.policyRoot).toBe(realpathSync(reusable));
    expect(withSnapshotPolicy.liveProjectRoot).toBe(realpathSync(live));
    expect(withSnapshotPolicy.timeoutMs).toBe(30_000);
    expect(withSnapshotPolicy.eslintCliPath).toBe(realpathSync(eslintCli));
    expect(withSnapshotPolicy.environment).toEqual({ NODE_ENV: 'test' });
    expect(withSnapshotPolicy.policyFiles).toEqual(['tsconfig.json']);

    expect(() =>
      parseArguments([
        '--analyzer-name',
        'eslint-lint',
        '--project-root',
        reusable,
        '--policy-root',
        PACKAGE_ROOT,
        '--tool-root',
        PACKAGE_ROOT,
        '--config',
        'eslint.config.mjs',
      ]),
    ).toThrow('ESLint adapter requires at least one --pattern');
  });
});
