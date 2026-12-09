import path from 'node:path';
import { runGit } from '../diff/git/repository/command.mts';
import { byText } from '../../shared/text-order/by-text.mts';

const git: (
  root: string,
  commandArguments: readonly string[],
  options: { readonly environment: Readonly<Record<string, string>> | undefined },
) => string = runGit;
const textOrder: (first: string, second: string) => number = byText;

const CONFIG_FILE_NAMES = new Set([
  'nitpicker.config.json',
  'package.json',
  'tsconfig.json',
  'jsconfig.json',
  '.editorconfig',
  'pyproject.toml',
  'setup.cfg',
  'ruff.toml',
  '.ruff.toml',
  'mypy.ini',
  'pyrightconfig.json',
  'build.gradle',
  'build.gradle.kts',
  'settings.gradle',
  'settings.gradle.kts',
  'pom.xml',
  'detekt.yml',
  '.prettierrc',
]);

const CONFIG_FILE_PATTERNS = [
  /^tsconfig\..+\.json$/u,
  /^eslint\.config\.[cm]?[jt]s$/u,
  /^\.prettierrc\..+$/u,
  /^prettier\.config\.[cm]?js$/u,
  /^vitest\.config\.[cm]?[jt]s$/u,
];

/** A custom rule file in a project's `.nitpicker/rules/` folder. */
const RULE_FILE = /(?:^|\/)\.nitpicker\/rules\/.+\.(?:ya?ml|json)$/iu;

function isConfigFile(file: string): boolean {
  const name = path.posix.basename(file);
  return (
    CONFIG_FILE_NAMES.has(name) ||
    CONFIG_FILE_PATTERNS.some((pattern) => pattern.test(name)) ||
    RULE_FILE.test(file)
  );
}

function listed(output: string): string[] {
  return output.split('\0').filter((file) => file !== '');
}

export function stagedConfigDrift(repositoryRoot: string, indexFile: string | undefined): string[] {
  const environment =
    indexFile === undefined
      ? undefined
      : { GIT_INDEX_FILE: path.resolve(repositoryRoot, indexFile) };
  const changed = [
    ...listed(git(repositoryRoot, ['diff', '--name-only', '-z'], { environment })),
    ...listed(
      git(repositoryRoot, ['ls-files', '--others', '--exclude-standard', '-z'], {
        environment,
      }),
    ),
  ];
  return [...new Set(changed.filter(isConfigFile))].sort(textOrder);
}

export function stagedConfigNotice(files: readonly string[]): string {
  if (files.length === 0) {
    return '';
  }
  return [
    'nitpicker: --staged judges the index but reads the config from the working tree,',
    ` and these files differ from the index: ${files.join(', ')}.`,
    ' Stage them, or run nitpicker without --staged.\n',
  ].join('');
}
