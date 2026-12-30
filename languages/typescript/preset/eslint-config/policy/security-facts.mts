import { execFile } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { promisify } from 'node:util';
import { pathInside } from '../../../../../shared/filesystem.mts';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import BROWSER_FRAMEWORKS from '../../../../../shared/library-behaviours/browser-frameworks.json' with { type: 'json' };
import { SQL_LIBRARIES } from '../../eslint-plugin/rules/security/sql/sql-libraries.mts';
import { codeExtensionNames, codeExtensions } from '../../layout.mts';
import { underRoot } from '../../layout/source-root/root-paths.mts';
import { nonProductionFolders } from '../../structure/reuse/reuse-paths.mts';
import { packageMajorOf, readDependencyNames, storyGlobs } from '../scope-support.mts';
import { GIT_TIMEOUT_MS } from '../../../../../shared/processes/deadlines.mts';

export type SecurityFacts = {
  readonly browser: boolean;
  readonly sqlLibrary: string | undefined;
  readonly yamlMajor: number | undefined;
  readonly nodeFetchTimeout: boolean;
  readonly httpDefaults: readonly string[];
};

export type SecurityScope = {
  readonly react: boolean;
  readonly security?: Partial<SecurityFacts> | undefined;
};

export const SECURITY_RULES = [
  'nitpicker/no-disabled-tls-verification',
  'nitpicker/no-sql-string-building',
  'nitpicker/no-unsafe-deserialization',
  'nitpicker/no-weak-hash',
  'nitpicker/require-http-timeout',
];

const SUPPORT_FOLDERS = [...nonProductionFolders(), 'test-support', '.storybook', 'mocks'];
const SUPPORT_FILES = ['setupTests', 'setup-tests', 'test-setup', 'vitest.setup', 'jest.setup'];
const DEFAULTS_TEXTS = ['defaults.timeout', 'setGlobalDispatcher'];
const FIRST_NODE_FETCH_WITHOUT_TIMEOUT = 3;
const GLOB_CHARACTERS = /[*?[\\\]]/gu;
const MAX_LISTING_BYTES = 16 * 1024 * 1024;
const NOT_ZERO = '(?!0\\b|undefined\\b|null\\b|false\\b)[\\w(]';
const AXIOS_BINDING =
  /(?:import\s+(\w+)\s+from|(?:const|let|var)\s+(\w+)\s*=\s*require\()\s*['"]axios['"]/gu;
const UNDICI_IMPORT = /(?:from\s*|require\(\s*)['"]undici['"]/u;
const GLOBAL_DISPATCHER = /\bsetGlobalDispatcher\s*\(/u;
const DISPATCHER_TIMEOUT = new RegExp(
  `\\b(?:headers|body|connect)Timeout\\s*:\\s*${NOT_ZERO}`,
  'u',
);

export function securitySupportGlobs(): string[] {
  return [
    ...SUPPORT_FOLDERS.map((folder) => `**/${folder}/**`),
    ...SUPPORT_FILES.map((name) => `**/${name}.${codeExtensions}`),
    ...storyGlobs,
  ];
}

type SourceFiles = {
  readonly sourceRoots: readonly string[];
  readonly isSourceFile: (file: string) => boolean;
};

const runGit = promisify(execFile);

function codeBelow(roots: readonly string[]): string[] {
  return roots.flatMap((root) =>
    codeExtensionNames.map((extension) =>
      underRoot(root.replaceAll(GLOB_CHARACTERS, String.raw`\$&`), `*.${extension}`),
    ),
  );
}

async function filesSettingDefaults(
  projectRoot: string,
  sourceRoots: readonly string[],
): Promise<string[]> {
  const search = runGit(
    'git',
    [
      'grep',
      '--no-index',
      '--exclude-standard',
      '-l',
      '-F',
      ...DEFAULTS_TEXTS.flatMap((text) => ['-e', text]),
      '--',
      ...codeBelow(sourceRoots),
      ':(exclude)**/node_modules/**',
      ':(exclude)node_modules/**',
    ],
    { cwd: projectRoot, encoding: 'utf8', maxBuffer: MAX_LISTING_BYTES, timeout: GIT_TIMEOUT_MS },
  );
  const [found] = await Promise.allSettled([search]);
  return found.status === 'fulfilled' ? found.value.stdout.split('\n').filter(Boolean) : [];
}

function setsAxiosDefaults(text: string): boolean {
  return [...text.matchAll(AXIOS_BINDING)].some((match) => {
    const name = String(match[1] ?? match[2]);
    return new RegExp(
      `\\b${escapeRegExp(name)}\\.defaults\\.timeout\\s*=\\s*${NOT_ZERO}`,
      'u',
    ).test(text);
  });
}

function setsDispatcherTimeouts(text: string): boolean {
  return UNDICI_IMPORT.test(text) && GLOBAL_DISPATCHER.test(text) && DISPATCHER_TIMEOUT.test(text);
}

async function projectHttpDefaults(
  projectRoot: string,
  { sourceRoots, isSourceFile }: SourceFiles,
): Promise<string[]> {
  const files = await filesSettingDefaults(projectRoot, sourceRoots);
  const sources = files
    .filter((file) => isSourceFile(file))
    .map((file) => pathInside(projectRoot, file))
    .filter((full) => full !== undefined);
  const texts = await Promise.all(sources.map((full) => readFile(full, 'utf8')));
  return [
    ...(texts.some(setsAxiosDefaults) ? ['axios'] : []),
    ...(texts.some(setsDispatcherTimeouts) ? ['fetch'] : []),
  ];
}

/** The search for defaults runs beside the caller, who has other work until it reads the facts. */
export async function securityFactsFor(
  projectRoot: string,
  layout: SourceFiles,
): Promise<SecurityFacts> {
  const httpDefaults = projectHttpDefaults(projectRoot, layout);
  const names = readDependencyNames(projectRoot);
  const nodeFetch = names.includes('node-fetch')
    ? packageMajorOf(projectRoot, 'node-fetch')
    : undefined;
  return {
    browser: names.some((name) => BROWSER_FRAMEWORKS.includes(name)),
    sqlLibrary: SQL_LIBRARIES.find((name) => names.includes(name)),
    yamlMajor: names.includes('js-yaml') ? packageMajorOf(projectRoot, 'js-yaml') : undefined,
    nodeFetchTimeout: nodeFetch === undefined || nodeFetch < FIRST_NODE_FETCH_WITHOUT_TIMEOUT,
    httpDefaults: await httpDefaults,
  };
}

export function httpClientOptions({ react, security = {} }: SecurityScope): {
  fetch: true | 'server-code';
  nodeFetchTimeout: boolean;
} {
  return {
    fetch: react || security.browser === true ? 'server-code' : true,
    nodeFetchTimeout: security.nodeFetchTimeout !== false,
  };
}

export function securityRules({ react, security = {} }: SecurityScope): Record<string, unknown> {
  const sql = security.sqlLibrary === undefined ? {} : { sqlLibrary: security.sqlLibrary };
  const yaml = security.yamlMajor === undefined ? {} : { yamlMajor: security.yamlMajor };
  return {
    'nitpicker/no-disabled-tls-verification': 'error',
    'nitpicker/no-sql-string-building': ['error', sql],
    'nitpicker/no-unsafe-deserialization': ['error', yaml],
    'nitpicker/no-weak-hash': 'error',
    'nitpicker/require-http-timeout': [
      'error',
      { ...httpClientOptions({ react, security }), projectDefaults: security.httpDefaults ?? [] },
    ],
  };
}
