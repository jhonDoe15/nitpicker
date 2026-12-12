import path from 'node:path';
import picomatch from 'picomatch';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';

export type ResolvedDependency = {
  readonly resolved: string;
  readonly coreModule: boolean;
  readonly couldNotResolve: boolean;
  readonly dependencyTypes?: readonly unknown[];
};

export type PatternTest = (source: string, text: string) => boolean;

export type TypingContext = {
  readonly manifest: unknown;
  readonly resolveOptions: Readonly<Record<string, unknown>>;
  readonly baseDirectory: string;
  readonly transpileOptions: unknown;
  readonly matches: PatternTest;
};

const NODE_MODULES = 'node_modules';
const ALIASED = 'aliased';
const TSCONFIG_ALIAS = 'aliased-tsconfig';

const MANIFEST_TYPES: ReadonlyMap<string, string> = new Map([
  ['dependencies', 'npm'],
  ['devDependencies', 'npm-dev'],
  ['optionalDependencies', 'npm-optional'],
  ['peerDependencies', 'npm-peer'],
]);

const KNOWN_EXTENSION = /(?<extension>(?:\.d\.[cm]?ts|\.coffee\.md)$)/u;

export function patternTest(): PatternTest {
  const patterns = new Map<string, RegExp>();

  return (source, text) => {
    const pattern = patterns.get(source) ?? new RegExp(source);
    patterns.set(source, pattern);

    return pattern.test(text);
  };
}

export function extensionOf(fileName: string): string {
  return KNOWN_EXTENSION.exec(fileName)?.groups?.['extension'] ?? path.extname(fileName);
}

function isRelativeModuleName(name: string): boolean {
  return name.startsWith('./') || name.startsWith('../') || name === '.' || name === '..';
}

export function isExternalModule(
  resolved: string,
  folders: unknown = [NODE_MODULES],
  baseDirectory = '.',
): boolean {
  return (
    Boolean(resolved) &&
    listOf(folders).some((folder) =>
      path.isAbsolute(String(folder))
        ? path.resolve(baseDirectory, resolved).startsWith(String(folder))
        : resolved.includes(String(folder)),
    )
  );
}

function isSubpathImport(name: string, context: TypingContext): boolean {
  return (
    name.startsWith('#') &&
    Object.keys(fieldsOf(fieldOf(context.manifest, 'imports'))).some((key) =>
      context.matches(`^${key.replaceAll('*', '.+')}$`, name),
    )
  );
}

function workspacesOf(manifest: unknown): readonly unknown[] {
  const workspaces = fieldOf(manifest, 'workspaces');

  if (Array.isArray(workspaces)) {
    return workspaces;
  }

  return listOf(fieldOf(workspaces, 'packages'));
}

function isWorkspaceAliased(name: string, resolved: string, manifest: unknown): boolean {
  const workspaces = workspacesOf(manifest);

  if (workspaces.length === 0) {
    return false;
  }

  const globs = workspaces.map((workspace) =>
    typeof workspace === 'string' && workspace.endsWith('/')
      ? `${workspace}**`
      : `${String(workspace)}/**`,
  );

  return (
    picomatch.isMatch(resolved, globs) ||
    picomatch.isMatch(
      name,
      globs.map((glob) => `(node_modules/)?${glob}`),
    )
  );
}

function withoutExtension(file: string): string {
  const extension = extensionOf(file);

  return extension ? file.slice(0, -extension.length) : file;
}

function withoutIndex(file: string): string {
  return file.endsWith('/index') ? file.slice(0, -'/index'.length) : file;
}

function matchesBaseUrl(name: string, resolved: string, baseUrl: unknown): boolean {
  if (typeof baseUrl !== 'string' || !baseUrl || name === resolved) {
    return false;
  }

  const joined = withoutIndex(withoutExtension(path.posix.join(baseUrl, name)));

  return joined.endsWith(withoutIndex(withoutExtension(resolved)));
}

function matchesPaths(name: string, context: TypingContext, paths: unknown): boolean {
  return Object.keys(fieldsOf(paths)).some((key) =>
    context.matches(`^${key.replaceAll('*', '.+')}$`, name),
  );
}

function aliasTypes(name: string, resolved: string, context: TypingContext): string[] {
  if (isRelativeModuleName(name)) {
    return [];
  }

  const compilerOptions = fieldOf(fieldOf(context.transpileOptions, 'tsConfig'), 'options');
  const aliases = Object.keys(fieldsOf(context.resolveOptions['alias']));

  if (aliases.some((key) => name.startsWith(key))) {
    return [ALIASED, 'aliased-webpack'];
  }

  if (matchesBaseUrl(name, resolved, fieldOf(compilerOptions, 'baseUrl'))) {
    return [ALIASED, TSCONFIG_ALIAS, 'aliased-tsconfig-base-url'];
  }

  if (matchesPaths(name, context, fieldOf(compilerOptions, 'paths'))) {
    return [ALIASED, TSCONFIG_ALIAS, 'aliased-tsconfig-paths'];
  }

  if (isSubpathImport(name, context)) {
    return [ALIASED, 'aliased-subpath-import'];
  }

  return isWorkspaceAliased(name, resolved, context.manifest) ? [ALIASED, 'aliased-workspace'] : [];
}

export function packageRoot(name: string): string {
  if (!name || isRelativeModuleName(name)) {
    return name;
  }

  const parts = name.split('/');

  if (name.startsWith('@')) {
    return parts.length === 1 ? name : parts.slice(0, 2).join('/');
  }

  return textOf(parts[0]);
}

function owns(holder: unknown, key: string): boolean {
  if (holder === null || holder === undefined) {
    throw new TypeError('Cannot convert undefined or null to object');
  }

  if (typeof holder !== 'object' && typeof holder !== 'function') {
    return false;
  }

  return Object.hasOwn(holder, key);
}

function declaredTypes(manifest: unknown, name: string, prefix: string): string[] {
  const entry = path.posix.join(prefix, name);

  return Object.keys(fieldsOf(manifest))
    .filter((key) => key.includes('ependencies') && owns(fieldOf(manifest, key), entry))
    .map((key) => MANIFEST_TYPES.get(key) ?? 'npm-no-pkg');
}

function manifestTypes(name: string, manifest: unknown, modules: unknown): string[] {
  if (!manifest) {
    return ['npm-unknown'];
  }

  const declared = declaredTypes(manifest, name, '');
  const folders = modules ? listOf(modules) : [NODE_MODULES, 'node_modules/@types'];

  const typed =
    declared.length === 0 && folders.some((folder) => String(folder).includes('@types'))
      ? declaredTypes(manifest, name, '@types')
      : declared;

  return typed.length === 0 ? ['npm-no-pkg'] : typed;
}

function isBundled(name: string, manifest: unknown): boolean {
  const bundled: unknown =
    fieldOf(manifest, 'bundledDependencies') || fieldOf(manifest, 'bundleDependencies');

  if (!bundled) {
    return false;
  }

  const includes: unknown = fieldOf(Object(bundled), 'includes');

  if (typeof includes !== 'function') {
    throw new TypeError('bundledDependencies.includes is not a function');
  }

  const found: unknown = Reflect.apply(includes, bundled, [name]);

  return Boolean(found);
}

function externalTypes(dependency: ResolvedDependency, name: string, context: TypingContext) {
  if (!isExternalModule(dependency.resolved, [NODE_MODULES], context.baseDirectory)) {
    return ['localmodule'];
  }

  const modules = context.resolveOptions['modules'];
  const types = manifestTypes(packageRoot(name), context.manifest, modules);

  return isBundled(name, context.manifest) ? [...types, 'npm-bundled'] : types;
}

function locatedTypes(
  dependency: ResolvedDependency,
  name: string,
  context: TypingContext,
): string[] {
  const aliases = aliasTypes(name, dependency.resolved, context);
  const { modules } = context.resolveOptions;
  const external = isExternalModule(dependency.resolved, modules, context.baseDirectory);

  if (dependency.coreModule) {
    return [...aliases, 'core'];
  }

  if (isRelativeModuleName(name) || (aliases.length > 0 && !external)) {
    return [...aliases, 'local'];
  }

  return external
    ? [...aliases, ...externalTypes(dependency, name, context)]
    : [...aliases, 'undetermined'];
}

export function dependencyTypesOf(
  dependency: ResolvedDependency,
  name: string,
  context: TypingContext,
): unknown[] {
  if (dependency.couldNotResolve) {
    return ['unknown'];
  }

  return [...locatedTypes(dependency, name, context), ...(dependency.dependencyTypes ?? [])];
}
