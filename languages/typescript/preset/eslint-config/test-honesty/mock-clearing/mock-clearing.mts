import { readFileSync } from 'node:fs';
import path from 'node:path';
import { projectFilePaths } from '../../../../../../shared/project-files/project-files.mts';
import { isFile } from '../../../../../../shared/filesystem.mts';
import { firstCaptures } from '../../../../../../shared/values/text/captures.mts';
import {
  MANIFEST,
  runnerReferences,
  type RunnerReferences,
  SPECIFIERS,
  withoutComments,
} from './runner-references.mts';

const RUNNER_CONFIG =
  /^(?:vite(?:st)?(?:\.[\w-]+)?\.config|vitest\.(?:workspace|projects)|jest\.config(?:\.[\w-]+)?)\.[cm]?[jt]s(?:on)?$/u;
const CLEARING_FLAG = /\b(?:clearMocks|resetMocks|mockReset)['"]?\s*:(?!\s*false\b)/u;
const CLEARING_CALL =
  /\b(?:clearAllMocks|resetAllMocks|mockClear|mockReset|mockRestore|resetCalls)\b(?!['"]\s*:)/u;
const RESTORING = /\b(?:restoreMocks['"]?\s*:(?!\s*false\b)|restoreAllMocks\b(?!['"]\s*:))/u;
const SELF_CLEARING_RUNNERS = /"(?:react-scripts|@craco\/craco|react-app-rewired)"\s*:/u;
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

function resolvedFile(candidates: readonly string[]): string | undefined {
  return candidates
    .flatMap((base) => [...CODE_EXTENSIONS, ...INDEX_FILES].map((suffix) => `${base}${suffix}`))
    .find(isFile);
}

function directlyRelated(
  file: string,
  { specifiers, paths }: RunnerReferences,
  projectRoot: string,
): string[] {
  const directory = path.dirname(file);
  const relative = specifiers.filter((specifier) => specifier.startsWith('.'));
  return [
    ...relative.map((specifier) => resolvedFile([path.resolve(directory, specifier)])),
    ...paths.map((each) =>
      resolvedFile([path.resolve(directory, each), path.resolve(projectRoot, each)]),
    ),
  ].flatMap((each) => (each === undefined ? [] : [each]));
}

type Source = { readonly file: string; readonly text: string };

function relatedSources(configFile: string, projectRoot: string): Source[] {
  const seen = new Set([configFile]);
  const queue = [{ file: configFile, depth: 0 }];
  const sources: Source[] = [];
  for (const { file, depth } of queue) {
    const references = runnerReferences(file);
    sources.push({ file, text: references.text });
    const next = depth < FOLLOWED_LEVELS ? directlyRelated(file, references, projectRoot) : [];
    for (const related of next.filter((each) => !seen.has(each))) {
      seen.add(related);
      queue.push({ file: related, depth: depth + 1 });
    }
  }
  return sources;
}

function holdsInCode({ file, text }: Source, test: (code: string) => boolean): boolean {
  return test(text) && test(withoutComments(file, text));
}

function hasUnknownBase(text: string): boolean {
  const packages = firstCaptures(text, SPECIFIERS).filter(
    (specifier) => !(specifier.startsWith('.') || specifier.startsWith('/')),
  );
  return (
    packages.some(
      (specifier) =>
        PROJECT_ALIAS.test(specifier) ||
        (SHARED_CONFIG.test(specifier) && !TOOLING.test(specifier)),
    ) || firstCaptures(text, PRESETS).some((preset) => !KNOWN_PRESETS.test(preset))
  );
}

function clears(text: string): boolean {
  return CLEARING_FLAG.test(text) || CLEARING_CALL.test(text);
}

function restores(text: string): boolean {
  return RESTORING.test(text);
}

function manifestClears(text: string): boolean {
  return SELF_CLEARING_RUNNERS.test(text) || (text.includes('"jest"') && CLEARING_FLAG.test(text));
}

function manifestClearing(file: string): Clearing | undefined {
  const text = readFileSync(file, 'utf8');
  if (manifestClears(text)) {
    return 'clears';
  }
  return text.includes('"jest"') && RESTORING.test(text) ? 'restores' : undefined;
}

function clearingOf(file: string, projectRoot: string): Clearing | undefined {
  if (path.basename(file) === MANIFEST) {
    return manifestClearing(file);
  }
  const sources = relatedSources(file, projectRoot);
  if (
    sources.slice(0, 1).some((config) => holdsInCode(config, hasUnknownBase)) ||
    sources.some((each) => holdsInCode(each, clears))
  ) {
    return 'clears';
  }
  return sources.some((each) => holdsInCode(each, restores)) ? 'restores' : undefined;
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
