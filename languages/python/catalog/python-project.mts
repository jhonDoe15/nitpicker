import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import type {
  FileEntry,
  FileSource,
  TypeCheckerHints,
} from '../adapters/execution/typed/project-types.mts';
import { isDirectory } from '../../../shared/filesystem.mts';
import { largest, smallest } from '../../../shared/lists/lists.mts';

const HINT_FILES = [
  'pyproject.toml',
  'ruff.toml',
  '.ruff.toml',
  'setup.cfg',
  'tox.ini',
  'pytest.ini',
  'Pipfile',
  '.pre-commit-config.yaml',
];
const REQUIREMENT_DIRECTORY = 'requirements';
const REQUIREMENT_FILE = /requirements.*\.(?:txt|in)$/;
const BLACK_HINT = new RegExp(
  [
    String.raw`^\s*\[tool\.black\]`,
    String.raw`^\s*(?:commands\s*=\s*)?black(?![\w.-])`,
    String.raw`["']black(?![\w.-])`,
    String.raw`psf/black(?:-pre-commit-mirror)?(?![\w-])`,
    String.raw`id:\s*black(?:-jupyter)?\s*$`,
  ].join('|'),
  'm',
);
const TYPE_CONFIG_FILES = ['mypy.ini', '.mypy.ini', 'pyrightconfig.json'];
const TYPE_CHECKER_HINTS: Readonly<Record<'mypy' | 'pyright' | 'basedpyright', TypeCheckerHints>> =
  {
    mypy: {
      configured: /^\s*\[{1,2}\s*(?:tool\.)?mypy[\].\s-]/m,
      configFiles: ['mypy.ini', '.mypy.ini'],
      declared: /(?:^\s*|["'])mypy(?![\w.-])|mirrors-mypy/m,
    },
    pyright: {
      configured: /^\s*\[\s*tool\.pyright\s*\]/m,
      configFiles: ['pyrightconfig.json'],
      declared: /(?:^\s*|["'])pyright(?![\w.-])|pyright-python/m,
    },
    basedpyright: {
      configured: /^\s*\[\s*tool\.basedpyright\s*\]/m,
      configFiles: [],
      declared: /(?:^\s*|["'])basedpyright(?![\w.-])|basedpyright-pre-commit/m,
    },
  };
const CONFIGURED_WEIGHT = 2;
const RUFF_FORMAT_HINT = /^\s*\[tool\.ruff\.format\]|ruff-format|^\s*\[format\]/m;
const MINIMUM_MINOR = 8;
const LOWER_BOUND = /^(>=|~=|==|\^|~|>)?\s*v?3\.(\d+)/;
const REQUIRES_PYTHON = [
  /^\s*requires-python\s*=\s*["']([^"']+)["']/m,
  /^\s*python_requires\s*=\s*(\S.*)$/m,
  /^\s*python\s*=\s*["']([^"']+)["']/m,
];
export const INSTALLED_DIRECTORIES = ['__pycache__', 'node_modules', 'site-packages'];
export const DOCUMENTATION_DIRECTORIES = ['docs', 'doc', 'examples', 'scripts'];
export const TEST_DIRECTORIES = ['tests', 'test'];
export const TOP_LEVEL_TEST_DIRECTORIES = ['testing'];
export const ROOT_TEST_DIRECTORIES = [...TEST_DIRECTORIES, ...TOP_LEVEL_TEST_DIRECTORIES];

export const NON_SOURCE_DIRECTORIES: ReadonlySet<string> = new Set([
  ...TEST_DIRECTORIES,
  ...DOCUMENTATION_DIRECTORIES,
  'build',
  'dist',
  'env',
  'venv',
  ...INSTALLED_DIRECTORIES,
]);
export const NON_SOURCE_FILES: ReadonlySet<string> = new Set(['conftest.py']);

export function readFileEntries(projectRoot: string, names: readonly string[]): FileEntry[] {
  return names
    .filter((name) => isFile(path.join(projectRoot, name)))
    .map((name) => [name, readFileSync(path.join(projectRoot, name), 'utf8')]);
}

function readFiles(projectRoot: string, names: readonly string[]): string[] {
  return readFileEntries(projectRoot, names).map(([, text]) => text);
}

function requirementsInDirectory(projectRoot: string): string[] {
  const directory = path.join(projectRoot, REQUIREMENT_DIRECTORY);
  return isDirectory(directory)
    ? readdirSync(directory)
        .filter((name) => name.endsWith('.txt') || name.endsWith('.in'))
        .map((name) => path.posix.join(REQUIREMENT_DIRECTORY, name))
    : [];
}

export function requirementFiles(projectRoot: string): string[] {
  return [
    ...readdirSync(projectRoot).filter((name) => REQUIREMENT_FILE.test(name)),
    ...requirementsInDirectory(projectRoot),
  ];
}

export function readProjectHints(projectRoot: string): string {
  return readFiles(projectRoot, [...HINT_FILES, ...requirementFiles(projectRoot)]).join('\n');
}

function formatterOf(hints: string): string {
  return BLACK_HINT.test(hints) && !RUFF_FORMAT_HINT.test(hints) ? 'black' : 'ruff';
}

export function detectFormatter(projectRoot: string, setting?: string): string {
  return setting ?? formatterOf(readProjectHints(projectRoot));
}

function isHintFile(file: string): boolean {
  return (
    HINT_FILES.includes(file) ||
    (!file.includes('/') && REQUIREMENT_FILE.test(file)) ||
    new RegExp(String.raw`^${REQUIREMENT_DIRECTORY}/[^/]+\.(?:txt|in)$`).test(file)
  );
}

export function detectFormatterFromSource(source: FileSource, setting?: string): string {
  if (setting !== undefined) {
    return setting;
  }
  const texts = source.readMany(source.paths().filter(isHintFile));
  return formatterOf([...texts.values()].join('\n'));
}

function lowestMinor(specifier: string): number {
  const alternatives = specifier.split('||').flatMap((alternative) => {
    const bounds = alternative.split(',').flatMap((clause) => {
      const bound = LOWER_BOUND.exec(clause.trim());
      return bound === null ? [] : [Number(bound[2]) + (bound[1] === '>' ? 1 : 0)];
    });
    return bounds.length === 0 ? [] : [largest(bounds)];
  });
  return alternatives.length === 0
    ? MINIMUM_MINOR
    : Math.max(MINIMUM_MINOR, smallest(alternatives));
}

export function detectTargetVersion(projectRoot: string): string {
  const hints = readFiles(projectRoot, ['pyproject.toml', 'setup.cfg']).join('\n');
  const specifier = REQUIRES_PYTHON.map((pattern) => pattern.exec(hints)?.[1]).find(
    (found) => found !== undefined,
  );
  return `py3${String(lowestMinor(specifier ?? ''))}`;
}

export function detectTypeCheckers(projectRoot: string, setting?: string): string[] {
  if (setting !== undefined) {
    return [setting];
  }
  const texts = readFileEntries(projectRoot, [
    ...HINT_FILES,
    ...requirementFiles(projectRoot),
    ...TYPE_CONFIG_FILES,
  ]);
  const basedpyright = typeCheckerScore(texts, TYPE_CHECKER_HINTS.basedpyright);
  const scores = Object.entries(TYPE_CHECKER_HINTS).map(([checker, hints]): [string, number] => [
    checker,
    typeCheckerScore(texts, hints, checker === 'pyright' && basedpyright > 0),
  ]);
  const best = largest(scores.map(([, score]) => score));
  return best === 0 ? [] : scores.filter(([, score]) => score === best).map(([checker]) => checker);
}

function typeCheckerScore(
  texts: readonly FileEntry[],
  { configured, configFiles, declared }: TypeCheckerHints,
  sharesConfig = false,
): number {
  const hasConfig =
    !sharesConfig &&
    texts.some(([file, text]) => configFiles.includes(file) || configured.test(text));
  const isDeclared = texts.some(([, text]) => declared.test(text));
  return (hasConfig ? CONFIGURED_WEIGHT : 0) + (isDeclared ? 1 : 0);
}

export function detectSourceRoots(projectRoot: string, setting?: readonly string[]): string[] {
  if (setting !== undefined) {
    return setting.map((root) =>
      path.posix.normalize(root.replaceAll('\\', '/')).replace(/(.)\/+$/, '$1'),
    );
  }
  if (isDirectory(path.join(projectRoot, 'src'))) {
    return ['src'];
  }
  const packages = readdirSync(projectRoot, { withFileTypes: true })
    .filter(
      (entry) =>
        entry.isDirectory() &&
        !entry.name.startsWith('.') &&
        !NON_SOURCE_DIRECTORIES.has(entry.name) &&
        !TOP_LEVEL_TEST_DIRECTORIES.includes(entry.name) &&
        existsSync(path.join(projectRoot, entry.name, '__init__.py')),
    )
    .map((entry) => entry.name)
    .sort();
  return packages.length > 0 ? packages : ['.'];
}

export function importRoots(projectRoot: string, sourceRoots: readonly string[]): string[] {
  const roots = sourceRoots.map((root) => {
    const absolute = path.resolve(projectRoot, root);
    return existsSync(path.join(absolute, '__init__.py')) ? path.dirname(absolute) : absolute;
  });
  return [...new Set(roots)];
}

export function readOptional(file: string): string {
  return existsSync(file) ? readFileSync(file, 'utf8') : '';
}

function isFile(file: string): boolean {
  return existsSync(file) && statSync(file).isFile();
}
