import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import {
  ancestorDirectories as untypedAncestorDirectories,
  readTextIfExists as untypedReadTextIfExists,
} from '../../../../shared/filesystem.mts';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import type { ResolvedLayout } from '../typed/layout-types.mts';
import { codeExtensions } from '../layout.mts';
import { projectConfigFile } from '../test-environment/config-files.mts';
import { nestEntryPoints } from './nest/nest-project.mts';
import { startedFiles } from './started-files/started-files.mts';
import { detectedMajor, lowestPeerMajor } from '../dependency-versions/detected-version.mts';

const REACT_PACKAGE = 'react';
type Scope = 'react' | 'i18n' | 'icons';
type Manifest = Readonly<Record<string, unknown>>;
type FrameworkConventions = { defaultExports: string[]; entryPoints: string[] };

const readTextIfExists: (file: string) => string = untypedReadTextIfExists;
const ancestorDirectories: (directory: string) => string[] = untypedAncestorDirectories;

const scopePackages: Readonly<Record<Scope, readonly string[]>> = {
  react: ['react'],
  i18n: ['react-intl', '@formatjs/intl'],
  icons: [
    'lucide-react',
    'react-icons',
    '@heroicons/react',
    '@mui/icons-material',
    '@tabler/icons-react',
    '@phosphor-icons/react',
    'phosphor-react',
    '@radix-ui/react-icons',
    '@fortawesome/react-fontawesome',
    '@fortawesome/free-solid-svg-icons',
    '@iconify/react',
    'react-feather',
    '@ant-design/icons',
    '@chakra-ui/icons',
    '@primer/octicons-react',
    '@carbon/icons-react',
    '@fluentui/react-icons',
    '@remixicon/react',
    '@mdi/js',
    '@mdi/react',
    '@expo/vector-icons',
    'react-native-vector-icons',
  ],
};

export const storySuffixes = ['stories', 'story'];
export const storyGlobs = [`**/*.{${storySuffixes.join(',')}}.${codeExtensions}`];

const storybookPackage = /^(?:storybook|@storybook\/.+)$/u;
const configExtensions = ['js', 'mjs', 'cjs', 'ts', 'mts', 'cts'];
const nextRouteFiles = [
  'page',
  'layout',
  'loading',
  'error',
  'global-error',
  'not-found',
  'template',
  'default',
  'route',
  'forbidden',
  'unauthorized',
  'sitemap',
  'robots',
  'manifest',
  'icon',
  'apple-icon',
  'opengraph-image',
  'twitter-image',
];
const nextConventionGlobs = [
  `{app,src/app}/**/{${nextRouteFiles.join(',')}}.${codeExtensions}`,
  `{pages,src/pages}/**/*.${codeExtensions}`,
  `{middleware,src/middleware,proxy,src/proxy}.${codeExtensions}`,
];
const reactRouterGlobs = [
  `app/{root,routes,entry.client,entry.server}.${codeExtensions}`,
  `app/routes/**/*.${codeExtensions}`,
];
const reactRouterPackage = /^(?:@react-router\/dev|@remix-run\/.+)$/u;
const expoRouterGlobs = [`{app,src/app}/**/*.${codeExtensions}`];
const moduleScript = /<script\b([^>]*)>/giu;
const moduleType = /\btype\s*=\s*["']module["']/iu;
const scriptSource = /\bsrc\s*=\s*["']([^"']+)["']/iu;
const conventionalViteEntries = ['tsx', 'ts', 'jsx', 'js'].map((extension) => `main.${extension}`);

export function isStorybookPackage(name: string): boolean {
  return storybookPackage.test(name);
}

function directoryEntries(directory: string): Set<string> {
  return new Set(existsSync(directory) ? readdirSync(directory) : []);
}

function hasConfigFile(entries: ReadonlySet<string>, stem: string): boolean {
  return configExtensions.some((extension) => entries.has(`${stem}.${extension}`));
}

function beforeQuery(text: string): string {
  return text.split('?', 1).join('');
}

function indexHtmlEntries(projectRoot: string): string[] {
  return [...readTextIfExists(path.join(projectRoot, 'index.html')).matchAll(moduleScript)]
    .map(([, attributes = '']) =>
      moduleType.test(attributes) ? scriptSource.exec(attributes)?.[1] : undefined,
    )
    .flatMap((source) =>
      source === undefined || /^[a-z]+:/iu.test(source)
        ? []
        : [beforeQuery(path.posix.normalize(source.replace(/^\/+/u, '')))],
    );
}

function viteEntryPoints(projectRoot: string): string[] {
  const declared = indexHtmlEntries(projectRoot);
  if (declared.length > 0) {
    return declared;
  }
  const sourceEntries = directoryEntries(path.join(projectRoot, 'src'));
  const conventional = conventionalViteEntries.find((file) => sourceEntries.has(file));
  return conventional === undefined ? [] : [`src/${conventional}`];
}

function repositoryAncestors(projectRoot: string): string[] {
  const chain = ancestorDirectories(projectRoot);
  const repository = chain.findIndex((directory) => existsSync(path.join(directory, '.git')));
  return repository <= 0 ? [] : chain.slice(1, repository + 1);
}

function workspaceUsesStorybook(projectRoot: string): boolean {
  return repositoryAncestors(projectRoot).some(
    (directory) =>
      readDependencyNames(directory).some(isStorybookPackage) ||
      existsSync(path.join(directory, '.storybook')),
  );
}

function detectedFrameworks(
  projectRoot: string,
  names: readonly string[],
  entries: ReadonlySet<string>,
) {
  return {
    next: names.includes('next') || hasConfigFile(entries, 'next.config'),
    storybook:
      names.some(isStorybookPackage) ||
      entries.has('.storybook') ||
      workspaceUsesStorybook(projectRoot),
    vite: names.includes('vite') || hasConfigFile(entries, 'vite.config'),
    reactRouter:
      names.some((name) => reactRouterPackage.test(name)) ||
      hasConfigFile(entries, 'react-router.config'),
  };
}

export function frameworkConventions(projectRoot: string): FrameworkConventions {
  const names = readDependencyNames(projectRoot);
  const { next, storybook, vite, reactRouter } = detectedFrameworks(
    projectRoot,
    names,
    directoryEntries(projectRoot),
  );
  const started = startedFiles(projectRoot);
  return {
    defaultExports: [
      ...started.defaultExports,
      ...(next ? nextConventionGlobs : []),
      ...(storybook ? storyGlobs : []),
      ...(names.includes('expo-router') ? expoRouterGlobs : []),
      ...(reactRouter ? reactRouterGlobs : []),
    ],
    entryPoints: [
      ...new Set([
        ...(vite ? viteEntryPoints(projectRoot) : []),
        ...nestEntryPoints(projectRoot),
        ...started.entryPoints,
      ]),
    ],
  };
}

export function readManifest(projectRoot: string): Manifest {
  try {
    const parsed: unknown = JSON.parse(
      readFileSync(path.join(projectRoot, 'package.json'), 'utf8'),
    );
    return fieldsOf(parsed);
  } catch {
    return {};
  }
}

export function readDependencyNames(projectRoot: string): string[] {
  const manifest = readManifest(projectRoot);
  return [
    ...Object.keys(fieldsOf(manifest['dependencies'])),
    ...Object.keys(fieldsOf(manifest['devDependencies'])),
  ];
}

const vitestGlobals = /\bglobals\s*:\s*true\b/u;

function vitestCleansUp(projectRoot: string): boolean {
  if (!readDependencyNames(projectRoot).includes('vitest')) {
    return true;
  }
  const configFile = projectConfigFile(projectRoot);
  return configFile !== undefined && vitestGlobals.test(readTextIfExists(configFile));
}

const AUTO_CLEANUP: Readonly<Record<string, (projectRoot: string) => boolean>> = {
  vitest: vitestCleansUp,
  jest: () => true,
  mocha: () => true,
  node: () => false,
};

export function testsCleanUpAutomatically(projectRoot: string, runner: string = 'vitest'): boolean {
  return (AUTO_CLEANUP[runner] ?? vitestCleansUp)(projectRoot);
}

export function isReactNativePackage(name: string): boolean {
  return name === 'react-native' || name === 'expo';
}

export function isScopePackage(scope: Scope, name: string): boolean {
  return scopePackages[scope].includes(name);
}

function supportedPackageNames(projectRoot: string): string[] {
  const manifest = readManifest(projectRoot);
  return [
    ...readDependencyNames(projectRoot),
    ...Object.keys(fieldsOf(manifest['peerDependencies'])).filter(
      (name) => fieldOf(fieldsOf(manifest['peerDependenciesMeta'])[name], 'optional') !== true,
    ),
    ...Object.keys(fieldsOf(manifest['optionalDependencies'])),
  ];
}

export function scopePackage(projectRoot: string, scope: Scope): string | undefined {
  return supportedPackageNames(projectRoot).find((name) => scopePackages[scope].includes(name));
}

export function hasScopePackage(projectRoot: string, scope: Scope): boolean {
  return scopePackage(projectRoot, scope) !== undefined;
}

export { detectedMajor as packageMajorOf };

export function reactMajorOf(projectRoot: string): number | undefined {
  return lowestPeerMajor(projectRoot, REACT_PACKAGE) ?? detectedMajor(projectRoot, REACT_PACKAGE);
}

export function isReactProject({
  projectRoot,
  react = {},
}: {
  projectRoot: string;
  react?: Readonly<Record<string, unknown>>;
}): boolean {
  const enabled = react['enabled'];
  return typeof enabled === 'boolean' ? enabled : hasScopePackage(projectRoot, REACT_PACKAGE);
}

export function productionScope(
  layout: Pick<ResolvedLayout, 'sourceGlobs' | 'testGlobs' | 'sourceTestDirectoryGlobs'>,
): { files: string[]; ignores: string[] } {
  return {
    files: layout.sourceGlobs,
    ignores: [...layout.testGlobs, ...layout.sourceTestDirectoryGlobs],
  };
}
