import { existsSync, globSync, readFileSync, statSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import type * as Vite from 'vite';
import { configDefaults, defineConfig } from 'vitest/config';
import type { TestProjectConfiguration, ViteUserConfig } from 'vitest/config';

export function assertVite(module: unknown): asserts module is typeof Vite {
  if (typeof module !== 'object' || module === null || !('loadConfigFromFile' in module)) {
    throw new Error('nitpicker found no Vite next to the Vitest this project installs.');
  }
}
async function loadConfigFromFile(file: string) {
  const fromVitest = createRequire(createRequire(import.meta.url).resolve('vitest/package.json'));
  const viteRoot = path.dirname(fromVitest.resolve('vite/package.json'));
  const vite: unknown = await import(pathToFileURL(path.join(viteRoot, 'dist/node/index.js')).href);
  assertVite(vite);
  return vite.loadConfigFromFile({ command: 'serve', mode: 'test' }, file);
}
type NitpickerPolicy = {
  layout?: { sourceRoots?: string[]; testRoots?: string[]; colocatedTests?: boolean };
  exclude?: string[];
};
function isPolicy(value: unknown): value is NitpickerPolicy {
  return typeof value === 'object' && value !== null;
}
function readPolicy(file: string | undefined): NitpickerPolicy {
  const parsed: unknown = file ? JSON.parse(readFileSync(file, 'utf8')) : {};
  return isPolicy(parsed) ? parsed : {};
}
const policy = readPolicy(process.env['NITPICKER_POLICY']);
const PROJECT_ROOT = /^\.?(?:[/\\]\.?)*$/u;
function under(root: string, glob: string): string {
  return PROJECT_ROOT.test(root) ? glob : `${root}/${glob}`;
}
const sourceRoots: string[] = policy.layout?.sourceRoots ?? ['src'];
const testRoots: string[] = policy.layout?.testRoots ?? ['test', 'tests', '__tests__'];
const ROOT_FOLDERS =
  '{coverage,reports,target,out,public,storybook-static,tmp,temp,docs,bench{,mark,marks},example{,s}}';
const ROOT_EXCLUDES = ['**/.*/**', `${ROOT_FOLDERS}/**`];
const exclude: string[] = policy.exclude ?? [];
const testSupportDirectories = policy.layout?.colocatedTests === true ? ['test-support'] : [];
const codeExtensions = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';
const nitpickerExclude = [...configDefaults.exclude, ...exclude];
function testFiles(root: string) {
  return ['test', 'spec'].map((kind) => under(root, `**/*.${kind}.${codeExtensions}`));
}
const PROJECT_CONFIG_NAMES = ['vitest', 'vite'].flatMap((name) =>
  ['ts', 'mts', 'cts', 'js', 'mjs', 'cjs'].map((extension) => `${name}.config.${extension}`),
);
const unpinned = process.env['NITPICKER_INTERNAL_UNPINNED_MOCKS'] === '1';
const perProjectPins = { retry: 0, allowOnly: false, ...(unpinned ? {} : { restoreMocks: true }) };
const MINIMUM_TIMEOUT = 10_000;
type Timeouts = { testTimeout?: number; hookTimeout?: number };
function timeoutPins(test: Timeouts | undefined) {
  return {
    testTimeout: Math.max(test?.testTimeout ?? 0, MINIMUM_TIMEOUT),
    hookTimeout: Math.max(test?.hookTimeout ?? 0, MINIMUM_TIMEOUT),
  };
}
const globalPins = {
  bail: 0,
  passWithNoTests: false,
  dangerouslyIgnoreUnhandledErrors: false,
  update: 'none' as const,
};
const codeToken =
  /(["'])(?:\\[\s\S]|(?!\1)[^\\\n])*\1|`(?:\\[\s\S]|[^\\`])*`|\/\*[\s\S]*?(?:\*\/|$)|\/\/[^\n]*/gu;
const coverageIgnoreHint = /^\/[*/]\s*(?:v8|c8|istanbul)\s+ignore\b/u;
const stripCoverageIgnoreHints: Vite.Plugin = {
  name: 'nitpicker-strip-coverage-ignore-hints',
  enforce: 'pre',
  transform(code, id) {
    if (id.includes('/node_modules/') || !code.includes('ignore')) {
      return undefined;
    }
    const stripped = code.replaceAll(codeToken, (token) =>
      coverageIgnoreHint.test(token) ? token.replaceAll(/[^\n]/gu, ' ') : token,
    );
    return stripped === code ? undefined : { code: stripped };
  },
};
type InlineProject = Exclude<
  TestProjectConfiguration,
  string | Promise<unknown> | ((...parameters: never[]) => unknown)
>;

const PROJECT_CONFIG_FILE = /^vite(?:st)?(?:\.[\w-]+)?\.config\./u;
const WORKSPACES = /"workspaces"\s*:\s*[[{]/u;
const GLOB_CHARACTERS = /[*?[\]{}]/u;

function pinnedInline(entry: InlineProject, extended: Timeouts = {}): InlineProject {
  return {
    ...entry,
    plugins: [...(entry.plugins ?? []), stripCoverageIgnoreHints],
    test: { ...entry.test, ...perProjectPins, ...timeoutPins({ ...extended, ...entry.test }) },
  };
}
function configIn(directory: string) {
  return PROJECT_CONFIG_NAMES.map((name) => path.join(directory, name)).find((file) =>
    existsSync(file),
  );
}
function workspaceConfig(root: string): string | undefined {
  const folders = [root];
  for (const folder of folders) {
    const parent = path.dirname(folder);
    if (parent === folder || existsSync(path.join(folder, '.git'))) {
      return undefined;
    }
    const manifest = path.join(parent, 'package.json');
    const listed = existsSync(manifest) && WORKSPACES.test(readFileSync(manifest, 'utf8'));
    if (listed || existsSync(path.join(parent, 'pnpm-workspace.yaml'))) {
      return configIn(parent);
    }
    folders.push(parent);
  }
  return undefined;
}
function fromWorkspace<
  T extends { setupFiles?: unknown; include?: unknown; projects?: unknown; workspace?: unknown },
>(test: T, directory: string) {
  const setupFiles = setupFilesOf(test.setupFiles).map((file) =>
    file.startsWith('.') ? path.resolve(directory, file) : file,
  );
  const { include: _include, projects: _projects, workspace: _workspace, ...rest } = test;
  return { ...rest, setupFiles };
}
async function projectAt(projectPath: string): Promise<InlineProject> {
  const isFile = statSync(projectPath).isFile();
  const configFile = isFile ? projectPath : configIn(projectPath);
  const root = isFile ? path.dirname(projectPath) : projectPath;
  if (configFile === undefined) {
    return pinnedInline({ root });
  }
  const loaded = await loadConfigFromFile(configFile);
  return pinnedInline({ extends: configFile, root }, loaded?.config.test);
}
function isProjectMatch(match: string) {
  return statSync(match).isDirectory() || PROJECT_CONFIG_FILE.test(path.basename(match));
}
function projectPaths(patterns: readonly string[], root: string) {
  const negated = patterns
    .filter((pattern) => pattern.startsWith('!'))
    .map((pattern) => pattern.slice(1));
  return patterns
    .filter((pattern) => !pattern.startsWith('!'))
    .flatMap((pattern) =>
      GLOB_CHARACTERS.test(pattern)
        ? globSync(pattern, { cwd: root, exclude: (name) => name.includes('node_modules') })
            .map((match) => path.resolve(root, match))
            .filter(isProjectMatch)
        : [path.resolve(root, pattern)],
    )
    .filter(
      (match) => !negated.some((pattern) => path.matchesGlob(path.relative(root, match), pattern)),
    );
}
function pinnedProjects(
  entries: readonly TestProjectConfiguration[],
  root: string,
): TestProjectConfiguration[] {
  const paths = entries
    .filter((entry) => typeof entry === 'string')
    .map((entry) => entry.replace('<rootDir>', () => root));
  return [
    ...[...new Set(projectPaths(paths, root))].map(projectAt),
    ...entries.flatMap((entry): TestProjectConfiguration[] => {
      if (typeof entry === 'string') {
        return [];
      }
      if (typeof entry === 'function') {
        return [async (environment) => pinnedInline(await entry(environment))];
      }
      return [entry instanceof Promise ? entry.then(pinnedInline) : pinnedInline(entry)];
    }),
  ];
}
const coverage = {
  provider: 'v8' as const,
  experimentalAstAwareRemapping: true,
  include: sourceRoots.map((root) => under(root, `**/*.${codeExtensions}`)),
  exclude: [
    ...sourceRoots.flatMap((root) => [
      under(root, '**/__tests__/**'),
      ...testSupportDirectories.map((directory) => under(root, `**/${directory}/**`)),
      under(root, `**/*.{test,spec}.${codeExtensions}`),
    ]),
    ...(sourceRoots.some((root) => PROJECT_ROOT.test(root)) ? ROOT_EXCLUDES : []),
    ...['dist/**', 'build/**', 'generated/**', '**/*.d.ts'],
    ...sourceRoots.map((root) => under(root, '{main/,}vitest.config.ts')),
    ...exclude,
  ],
  reporter: ['text', 'json'],
  reportsDirectory: 'reports/quality/coverage',
};
const configWithoutProjectConfig = {
  plugins: [stripCoverageIgnoreHints],
  test: {
    ...globalPins,
    maxWorkers: 4,
    projects: Object.entries({ 'quality-unit': sourceRoots, 'quality-integration': testRoots }).map(
      ([name, roots]) =>
        pinnedInline({
          test: { name, include: roots.flatMap(testFiles), exclude: nitpickerExclude },
        }),
    ),
    coverage,
  },
};
function definesOwnTests(test: object) {
  return ['projects', 'workspace', 'include'].some((key) => Reflect.get(test, key) !== undefined);
}
function layeredTest(test: NonNullable<ViteUserConfig['test']>, root: string) {
  const { testNamePattern: _name, dir: _dir, outputFile: _out, ...ownTest } = test;
  return {
    ...ownTest,
    ...(test.projects && { projects: pinnedProjects(test.projects, root) }),
    ...(definesOwnTests(test)
      ? {}
      : { include: [...sourceRoots, ...testRoots].flatMap(testFiles) }),
    exclude: [...(test.exclude ?? []), ...nitpickerExclude],
    reporters: [],
    maxWorkers: 4,
    ...globalPins,
    ...perProjectPins,
    ...timeoutPins(test),
    coverage,
  };
}
async function layeredOnProjectConfig(projectConfigFile: string, root: string) {
  const loaded = await loadConfigFromFile(projectConfigFile);
  const directory = path.dirname(projectConfigFile);
  const found = { ...loaded?.config };
  const workspace = { ...found, test: fromWorkspace({ ...found.test }, directory) };
  const project = directory === root ? found : workspace;
  return {
    ...project,
    plugins: [...(project.plugins ?? []), stripCoverageIgnoreHints],
    test: layeredTest({ ...project.test }, root),
  };
}
function timeoutLimits() {
  const parsed: unknown = JSON.parse(process.env['NITPICKER_TEST_TIMEOUT_LIMITS'] || '{}');
  const limits = new Map<string, unknown>(Object.entries(isPolicy(parsed) ? parsed : {}));
  const testTimeout = limits.get('testTimeoutMs');
  const hookTimeout = limits.get('hookTimeoutMs');
  if (typeof testTimeout !== 'number') {
    throw new Error('Nitpicker test timeout settings are missing.');
  }
  return { testTimeout, ...(typeof hookTimeout === 'number' && { hookTimeout }) };
}
function setupFilesOf(value: unknown): string[] {
  return [value].flat().filter((entry): entry is string => typeof entry === 'string');
}
function timeoutSettings<T extends object>(test: T, setup: string) {
  const existing = 'setupFiles' in test ? test.setupFiles : [];
  return { ...test, ...timeoutLimits(), setupFiles: [setup, ...setupFilesOf(existing)] };
}

export async function layeredConfig(root = process.cwd()): Promise<ViteUserConfig> {
  const projectRoot = path.resolve(root);
  const projectConfigFile = configIn(projectRoot) ?? workspaceConfig(projectRoot);
  const config = await (projectConfigFile === undefined
    ? configWithoutProjectConfig
    : layeredOnProjectConfig(projectConfigFile, projectRoot));
  const setup = process.env['NITPICKER_TEST_TIMEOUT_SETUP'];
  if (!setup) {
    return config;
  }
  const projects = await Promise.all(
    (config.test.projects ?? []).map(async (entry) => {
      const project = await entry;
      if (typeof project !== 'object') {
        throw new Error('Nitpicker timeout scopes require inline Vitest projects.');
      }
      return { ...project, test: timeoutSettings({ ...project.test }, setup) };
    }),
  );
  const withProjects = config.test.projects === undefined ? {} : { projects };
  return { ...config, test: { ...timeoutSettings(config.test, setup), ...withProjects } };
}

async function projectPlugins(root: string) {
  const file = configIn(root) ?? workspaceConfig(root);
  return file === undefined ? [] : ((await loadConfigFromFile(file))?.config.plugins ?? []);
}

export default defineConfig(async () => ({
  plugins: [
    ...(await projectPlugins(process.cwd())),
    stripCoverageIgnoreHints,
    {
      name: 'nitpicker-quality-config',
      enforce: 'pre',
      config: async (u: ViteUserConfig) => layeredConfig(u.root),
    },
  ],
}));
