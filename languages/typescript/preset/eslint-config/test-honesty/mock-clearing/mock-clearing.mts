import { readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { projectFilePaths } from '../../typed/files/file-views.mts';

const RUNNER_CONFIG =
  /^(?:vite(?:st)?(?:\.[\w-]+)?\.config|vitest\.(?:workspace|projects)|jest\.config(?:\.[\w-]+)?)\.[cm]?[jt]s(?:on)?$/u;
const MANIFEST = 'package.json';
const CLEARING_FLAG = /\b(?:clearMocks|resetMocks|mockReset)['"]?\s*:(?!\s*false\b)/u;
const CLEARING_CALL =
  /\b(?:clearAllMocks|resetAllMocks|mockClear|mockReset|mockRestore|resetCalls)\b(?!['"]\s*:)/u;
const RESTORING = /\b(?:restoreMocks['"]?\s*:(?!\s*false\b)|restoreAllMocks\b(?!['"]\s*:))/u;
const SELF_CLEARING_RUNNERS = /"(?:react-scripts|@craco\/craco|react-app-rewired)"\s*:/u;
const SPECIFIERS = /(?:\bfrom\s+|\brequire\(\s*|\bimport\(\s*)['"]([^'"]+)['"]/gu;
const PATH_LITERALS = /['"`](?:<rootDir>\/)?([^'"`\s]+\.[cm]?[jt]sx?|\.{1,2}\/[^'"`\s.]+)['"`]/gu;
const PROJECT_ALIAS = /^(?:#|@\/|~\/)/u;
const FOLLOWED_LEVELS = 3;
const PRESETS = /\bpreset\s*:\s*['"]([^'"]+)['"]/gu;
const KNOWN_PRESETS = /^ts-jest(?:\/|$)/u;
const SHARED_CONFIG =
  /(?:^|[/@.-])(?:configs?|presets?|jest|vitest|test|testing|shared)(?:[/.-]|$)/u;
const TOOLING = new RegExp(
  [
    '^(?:node:',
    '(?:path|url|fs|os|module|process)$',
    'vite(?:st)?(?:\\/|$)',
    '@vitejs\\/',
    '@vitest\\/',
    'vite-',
    'unplugin-',
    '@rollup\\/',
    'rollup-plugin-',
    'ts-jest',
    'jest-',
    'babel-jest',
    '@swc\\/',
    '@testing-library\\/',
    'happy-dom',
    'jsdom',
    'dotenv',
    '@storybook\\/',
    '@sveltejs\\/',
    '@analogjs\\/',
    '@nx\\/)',
  ].join('|'),
  'u',
);
const CODE_EXTENSIONS = ['', '.ts', '.mts', '.cts', '.js', '.mjs', '.cjs', '.tsx', '.jsx'];
const INDEX_FILES = CODE_EXTENSIONS.slice(1).map((extension) => `/index${extension}`);

type Clearing = 'clears' | 'restores';
export type MockClearingScope = { readonly scope: string; readonly clearing: Clearing };

function readText(file: string): string | undefined {
  return statSync(file, { throwIfNoEntry: false })?.isFile() === true
    ? readFileSync(file, 'utf8')
    : undefined;
}

function matchesOf(text: string, pattern: RegExp): string[] {
  return [...text.matchAll(pattern)].map(([, value]) => String(value));
}

type Related = { readonly file: string; readonly text: string };

function resolvedFile(candidates: readonly string[]): Related | undefined {
  return candidates
    .flatMap((base) => [...CODE_EXTENSIONS, ...INDEX_FILES].map((suffix) => `${base}${suffix}`))
    .map((file) => ({ file, text: readText(file) }))
    .find((each): each is Related => each.text !== undefined);
}

function directlyRelated(file: string, text: string, projectRoot: string): Related[] {
  const directory = path.dirname(file);
  const relative = matchesOf(text, SPECIFIERS).filter((specifier) => specifier.startsWith('.'));
  const literals = matchesOf(text, PATH_LITERALS);
  return [
    ...relative.map((specifier) => resolvedFile([path.resolve(directory, specifier)])),
    ...literals.map((literal) =>
      resolvedFile([path.resolve(directory, literal), path.resolve(projectRoot, literal)]),
    ),
  ].flatMap((each) => (each === undefined ? [] : [each]));
}

function relatedTexts(configFile: string, text: string, projectRoot: string): string[] {
  const seen = new Map<string, string>();
  const queue = [{ file: configFile, text, depth: 0 }];
  for (const current of queue) {
    const unseen =
      current.depth < FOLLOWED_LEVELS
        ? directlyRelated(current.file, current.text, projectRoot).filter(
            (next) => next.file !== configFile,
          )
        : [];
    for (const next of unseen.filter(({ file }) => !seen.has(file))) {
      seen.set(next.file, next.text);
      queue.push({ ...next, depth: current.depth + 1 });
    }
  }
  return [...seen.values()];
}

function hasUnknownBase(text: string): boolean {
  const packages = matchesOf(text, SPECIFIERS).filter(
    (specifier) => !(specifier.startsWith('.') || specifier.startsWith('/')),
  );
  return (
    packages.some(
      (specifier) =>
        PROJECT_ALIAS.test(specifier) ||
        (SHARED_CONFIG.test(specifier) && !TOOLING.test(specifier)),
    ) || matchesOf(text, PRESETS).some((preset) => !KNOWN_PRESETS.test(preset))
  );
}

function clears(text: string): boolean {
  return CLEARING_FLAG.test(text) || CLEARING_CALL.test(text);
}

function manifestClears(text: string): boolean {
  return SELF_CLEARING_RUNNERS.test(text) || (text.includes('"jest"') && CLEARING_FLAG.test(text));
}

function clearingOf(file: string, projectRoot: string): Clearing | undefined {
  const text = [readText(file)].join('');
  if (path.basename(file) === MANIFEST) {
    if (manifestClears(text)) {
      return 'clears';
    }
    return text.includes('"jest"') && RESTORING.test(text) ? 'restores' : undefined;
  }
  const texts = [text, ...relatedTexts(file, text, projectRoot)];
  if (hasUnknownBase(text) || texts.some(clears)) {
    return 'clears';
  }
  return texts.some((each) => RESTORING.test(each)) ? 'restores' : undefined;
}

function isRunnerConfig(file: string): boolean {
  const name = path.posix.basename(file);
  return name === MANIFEST || RUNNER_CONFIG.test(name);
}

export function mockClearingScopes(projectRoot: string): MockClearingScope[] {
  return projectFilePaths(projectRoot)
    .filter(isRunnerConfig)
    .flatMap((file) => {
      const clearing = clearingOf(path.join(projectRoot, ...file.split('/')), projectRoot);
      return clearing === undefined ? [] : [{ scope: path.posix.dirname(file), clearing }];
    });
}
