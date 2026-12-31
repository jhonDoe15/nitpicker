import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, fieldsOf, listOf, stringsIn } from '../../../../../shared/values/readers.mts';
import type { Layout } from '../../typed/head-policy.mts';
import type { KnipConfig } from '../../../preset/unused-api/test-only/typed/knip-types.mts';
import { testFileEntryGlobs } from '../../../preset/unused-api/test-only/production-config.mts';
import { bundlerEntries, conventionalEntries } from './entries/bundler-entries.mts';
import { siblingImportEntries } from './entries/sibling-entries.mts';
import { compareText } from '../../../../../shared/paths/path-order.mts';
import { hasProjectFile } from '../../../preset/test-runner/detection/project-files.mts';
import { parsedTsconfig, readJsonc } from '../../../preset/modules/tsconfig-files.mts';
import { projectFilePaths } from '../../../../../shared/project-files/project-files.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';

type Mapping = { readonly output: string; readonly source: string };
type PackageEntriesTarget = {
  readonly projectRoot: string;
  readonly layout: Layout;
  readonly environment?: Environment | undefined;
};

const OUTPUT_FOLDERS = new Set([
  'dist',
  'build',
  'lib',
  'out',
  'esm',
  'cjs',
  'es',
  'umd',
  'module',
  'commonjs',
  'types',
  'typings',
]);
const ENTRY_FIELDS = ['main', 'module', 'types', 'typings', 'bin', 'exports'];
const OUTPUT_FILE = /\.(?:d\.)?[cm]?[jt]sx?$/u;
const SOURCE_FILE = /(?<!\.d)\.[cm]?tsx?$/u;
const SOURCE_EXTENSIONS = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';
const SKIPPED_FOLDERS = new Set(['node_modules', '.git']);
const FIXTURE_GLOBS = ['**/{fixtures,__fixtures__,testdata}/**'];

function readManifest(directory: string): unknown {
  const file = path.join(directory, 'package.json');
  if (!existsSync(file)) {
    return {};
  }
  try {
    const manifest: unknown = JSON.parse(readFileSync(file, 'utf8'));
    return typeof manifest === 'object' && manifest !== null ? manifest : {};
  } catch {
    return {};
  }
}

function withoutOutputFolders(segments: string[]): string[] {
  return segments.slice(segments.findIndex((segment) => !OUTPUT_FOLDERS.has(segment)));
}

const BUILD_CONFIGS = ['tsconfig.json', 'tsconfig.build.json'];

function relativeFolder(projectRoot: string, folder: string): string | undefined {
  const relative = path.relative(projectRoot, folder).split(path.sep).join('/');
  return relative.startsWith('..') ? undefined : relative;
}

function mayNameOutput(config: unknown): boolean {
  const options = fieldOf(config, 'compilerOptions');
  return [
    fieldOf(config, 'extends'),
    fieldOf(options, 'outDir'),
    fieldOf(options, 'declarationDir'),
  ].some((value) => value !== undefined);
}

function mappingsOf(projectRoot: string, file: string): Mapping[] {
  if (!mayNameOutput(readJsonc(file))) {
    return [];
  }
  const { options } = parsedTsconfig(file);
  const source =
    options.rootDir === undefined ? undefined : relativeFolder(projectRoot, options.rootDir);
  return [options.outDir, options.declarationDir].flatMap((folder) => {
    if (folder === undefined || source === undefined) {
      return [];
    }
    const output = relativeFolder(projectRoot, folder);
    return output === undefined || output === '' ? [] : [{ output, source }];
  });
}

function configuredMappings(projectRoot: string): Mapping[] {
  return BUILD_CONFIGS.map((name) => path.join(projectRoot, name))
    .filter((file) => existsSync(file))
    .flatMap((file) => mappingsOf(projectRoot, file));
}

function mappedByConfig(entry: string, mappings: readonly Mapping[]): string[] | undefined {
  const normalized = path.posix.normalize(entry);
  const mapping = mappings.find(({ output }) => normalized.startsWith(`${output}/`));
  if (mapping === undefined || !OUTPUT_FILE.test(normalized)) {
    return undefined;
  }
  const stem = normalized.slice(mapping.output.length + 1).replace(OUTPUT_FILE, '');
  return [`${mapping.source === '' ? '' : `${mapping.source}/`}${stem}.${SOURCE_EXTENSIONS}`];
}

function sourcePattern(
  entry: string,
  { sourceRoots, mappings }: { sourceRoots: readonly string[]; mappings: readonly Mapping[] },
): string[] {
  const configured = mappedByConfig(entry, mappings);
  if (configured !== undefined) {
    return configured;
  }
  const segments = path.posix.normalize(entry).split('/').filter(Boolean);
  if (segments[0] === '..' || !OUTPUT_FILE.test(entry)) {
    return [];
  }
  const rest = withoutOutputFolders(segments);
  if (rest.length === segments.length) {
    return SOURCE_FILE.test(entry) ? [segments.join('/')] : [];
  }
  const stem = rest.join('/').replace(OUTPUT_FILE, '');
  return sourceRoots.map((root) => path.posix.join(root, `${stem}.${SOURCE_EXTENSIONS}`));
}

export function publishedSourceEntries(
  projectRoot: string,
  sourceRoots: readonly string[],
): string[] {
  const manifest = readManifest(projectRoot);
  const mappings = configuredMappings(projectRoot);
  const entries = ENTRY_FIELDS.flatMap((field) => stringsIn(fieldOf(manifest, field)));
  const patterns = entries.flatMap((entry) => sourcePattern(entry, { sourceRoots, mappings }));
  return [...new Set(patterns)].toSorted(compareText);
}

function overlapsRoot(folder: string, roots: readonly string[]): boolean {
  return roots.some((root) => {
    const normalized = path.posix.normalize(root);
    return (
      normalized === '.' ||
      folder === normalized ||
      folder.startsWith(`${normalized}/`) ||
      normalized.startsWith(`${folder}/`)
    );
  });
}

function holdsRoot(projectRoot: string, folder: string, roots: readonly string[]): boolean {
  const base = path.join(projectRoot, folder);
  return roots.some((root) => hasProjectFile(base, root));
}

export function nestedPackageFolders(
  projectRoot: string,
  roots: readonly string[],
  configured: readonly string[] = [],
): string[] {
  const root = path.resolve(projectRoot);
  const folders = projectFilePaths(root, {
    includeIgnored: false,
    skipDirectory: (_absolute, entry) => SKIPPED_FOLDERS.has(entry.name),
  })
    .filter((file) => file.endsWith('/package.json'))
    .map((file) => path.posix.dirname(file))
    .filter(
      (folder) =>
        !(
          overlapsRoot(folder, roots) ||
          configured.includes(folder) ||
          holdsRoot(root, folder, roots)
        ),
    );
  return [...new Set(folders)].toSorted(compareText);
}

export function withPackageEntries(
  config: KnipConfig,
  { projectRoot, layout, environment }: PackageEntriesTarget,
): KnipConfig {
  const nested = nestedPackageFolders(
    projectRoot,
    [...layout.sourceRoots, ...layout.testRoots],
    Object.keys(fieldsOf(config['workspaces'])),
  );
  return {
    ...config,
    entry: [
      ...listOf(config['entry']),
      ...publishedSourceEntries(projectRoot, layout.sourceRoots),
      ...bundlerEntries(projectRoot),
      ...siblingImportEntries(projectRoot, layout, environment),
      ...conventionalEntries(layout.sourceRoots),
      ...testFileEntryGlobs(layout),
    ],
    ignoreFiles: [...listOf(config['ignoreFiles']), ...FIXTURE_GLOBS],
    ...(nested.length === 0
      ? {}
      : { ignoreWorkspaces: [...listOf(config['ignoreWorkspaces']), ...nested] }),
  };
}
