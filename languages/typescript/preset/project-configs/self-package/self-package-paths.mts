import { lstatSync, readFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { lazyTypeScriptApi } from '../../../typescript-api/lazy-typescript-api.mts';
import { ancestorDirectories, isFile } from '../../../../../shared/filesystem.mts';
import { parsedJsonc } from '../../../../../shared/jsonc/jsonc.mts';
import { depthFirst } from '../../../../../shared/traversal.mts';
import {
  fieldOf,
  fieldsOf,
  isText,
  optionalText,
  parseJson,
  textOf,
} from '../../../../../shared/values/readers.mts';

type Paths = Readonly<Record<string, readonly string[]>>;

const CONDITIONS = ['types', 'import', 'default', 'require', 'node'] as const;
const ENTRY_FIELDS = ['types', 'typings', 'main'] as const;

function packageManifest(projectDirectory: string): Record<string, unknown> | undefined {
  const file = path.join(projectDirectory, 'package.json');
  if (!isFile(file)) {
    return undefined;
  }
  const parsed = parsedJsonc(readFileSync(file, 'utf8'));
  return parsed.kind === 'json' ? fieldsOf(parsed.value) : undefined;
}

function isSymbolicLink(file: string): boolean {
  return lstatSync(file, { throwIfNoEntry: false })?.isSymbolicLink() === true;
}

function isLinkedWorkspacePackage(projectDirectory: string, name: string): boolean {
  return ancestorDirectories(path.dirname(path.resolve(projectDirectory))).some((directory) =>
    isSymbolicLink(path.join(directory, 'node_modules', name)),
  );
}

function conditionChildren(value: unknown): unknown[] {
  if (Array.isArray(value)) {
    return value;
  }
  if (typeof value !== 'object' || value === null) {
    return [];
  }
  const fields = fieldsOf(value);
  return CONDITIONS.map((condition) => fields[condition]);
}

function exportTarget(value: unknown): string | undefined {
  return [...depthFirst(value, conditionChildren)].find(isText);
}

function relativeTarget(target: string): string {
  return target.startsWith('./') || target.startsWith('../') ? target : `./${target}`;
}

function exportedPaths(name: string, exports: unknown): Record<string, string[]> {
  const fields = fieldsOf(exports);
  const keys = Object.keys(fields);
  const subpaths = keys.length > 0 && keys.every((key) => key.startsWith('.'));
  const entries: [string, unknown][] = subpaths ? Object.entries(fields) : [['.', exports]];
  const mapped = entries.flatMap(([subpath, value]): [string, string[]][] => {
    const target = exportTarget(value);
    const specifier = subpath === '.' ? name : `${name}/${subpath.replace(/^\.\//u, '')}`;
    return target === undefined ? [] : [[specifier, [relativeTarget(target)]]];
  });
  return Object.fromEntries(mapped);
}

function entryPaths(name: string, manifest: Record<string, unknown>): Record<string, string[]> {
  const entry = ENTRY_FIELDS.map((field) => optionalText(manifest[field])).find(Boolean);
  return {
    ...(entry === undefined ? {} : { [name]: [relativeTarget(entry)] }),
    [`${name}/*`]: ['./*'],
  };
}

export function selfPackagePaths(projectDirectory: string): Paths | undefined {
  const manifest = packageManifest(projectDirectory);
  const name = optionalText(manifest?.['name']);
  if (
    manifest === undefined ||
    name === undefined ||
    !isLinkedWorkspacePackage(projectDirectory, name)
  ) {
    return undefined;
  }
  return manifest['exports'] === undefined
    ? entryPaths(name, manifest)
    : exportedPaths(name, manifest['exports']);
}

function inheritedPaths(
  config: Record<string, unknown>,
  projectDirectory: string,
  typescript: typeof TypeScript,
): Paths | undefined {
  const parsed = typescript.parseJsonConfigFileContent(
    structuredClone(config),
    { ...typescript.sys, readDirectory: () => [] },
    projectDirectory,
  );
  const { paths, pathsBasePath } = parsed.options;
  if (paths === undefined) {
    return {};
  }
  if (!Object.values(paths).every((targets) => Array.isArray(targets) && targets.every(isText))) {
    return undefined;
  }
  const base = optionalText(fieldOf(parsed.options, 'baseUrl')) ?? textOf(pathsBasePath);
  return Object.fromEntries(
    Object.entries(paths).map(([key, targets]) => [
      key,
      targets.map((target) => path.resolve(base, target)),
    ]),
  );
}

type ConfigParts = {
  readonly config: Record<string, unknown>;
  readonly compilerOptions: Record<string, unknown>;
};

function configParts(text: string): ConfigParts {
  const config = fieldsOf(parseJson(text));
  return { config, compilerOptions: fieldsOf(config['compilerOptions']) };
}

function textWithPaths(
  { config, compilerOptions }: ConfigParts,
  paths: Readonly<Record<string, unknown>>,
): string {
  return `${JSON.stringify({ ...config, compilerOptions: { ...compilerOptions, paths } }, null, 2)}\n`;
}

export function withSelfPackagePaths(
  text: string,
  projectDirectory: string,
  typescript: () => typeof TypeScript = lazyTypeScriptApi,
): string {
  const self = selfPackagePaths(projectDirectory);
  if (self === undefined || Object.keys(self).length === 0) {
    return text;
  }
  const parts = configParts(text);
  const own = parts.compilerOptions['paths'];
  const known: Readonly<Record<string, unknown>> | undefined =
    own === undefined
      ? inheritedPaths(parts.config, projectDirectory, typescript())
      : fieldsOf(own);
  if (known === undefined) {
    return text;
  }
  const added = Object.fromEntries(Object.entries(self).filter(([key]) => !(key in known)));
  return Object.keys(added).length === 0 ? text : textWithPaths(parts, { ...known, ...added });
}

export function withInheritedPaths(
  text: string,
  projectDirectory: string,
  typescript: () => typeof TypeScript = lazyTypeScriptApi,
): string {
  const parts = configParts(text);
  if (parts.config['extends'] === undefined || parts.compilerOptions['paths'] !== undefined) {
    return text;
  }
  const inherited = inheritedPaths(parts.config, projectDirectory, typescript());
  return inherited === undefined || Object.keys(inherited).length === 0
    ? text
    : textWithPaths(parts, inherited);
}
