import path from 'node:path';
import { fieldOf } from '../../../../shared/values/readers.mts';
import {
  buildsExtensions,
  declaredNames,
  isCheckedFile,
  isDeclared,
  isGeneratedModule,
  topPackage,
} from '../../libraries/import-names.mts';
import { createModuleFiles } from './module-files.mts';
import type {
  ImportsByFile,
  ImportStatement,
  PythonModule,
} from '../analysis/typed/python-graph-types.mts';
import type { IngestedFinding } from '../../ingest/typed/ingest-types.mts';
import type {
  DeclaredNames,
  ModuleFiles,
  ProjectFiles,
  UnresolvedRequest,
} from './typed/import-scan-types.mts';

const UNRESOLVED_RULE = 'unresolved-import';
const ALWAYS_PRESENT = ['__future__', '__main__'];

function isChecked(statement: ImportStatement): boolean {
  return statement.typeOnly !== true && statement.guarded !== true;
}

function dottedNames(statement: ImportStatement): readonly string[] {
  if (statement.level > 0) {
    return statement.module === null ? [] : [statement.module];
  }
  return statement.module === null ? statement.names : [statement.module];
}

export function probedTops(imports: { readonly imports?: ImportsByFile }): string[] {
  const tops = Object.values(imports.imports ?? {}).flatMap((statements) =>
    statements
      .filter((statement) => isChecked(statement) && statement.level === 0)
      .flatMap((statement) => dottedNames(statement).map(topPackage)),
  );
  return [...new Set(tops)].sort();
}

function checkedFiles(imports: UnresolvedRequest['imports']): { file: string; kind?: string }[] {
  const entries = [
    ...imports.modules,
    ...(imports.others ?? []).filter(({ kind }) => kind === 'test'),
  ].filter(isCheckedFile);
  return [...new Map(entries.map((entry) => [entry.file, entry])).values()];
}

function projectNames(imports: UnresolvedRequest['imports']): Set<string> {
  const files = [...imports.modules, ...(imports.others ?? [])].map(({ file }) => file);
  return new Set(
    files.flatMap((file) =>
      file
        .replace(/\.py$/u, '')
        .split('/')
        .filter((part) => part !== '__init__'),
    ),
  );
}

function topDirectory({ file, module }: PythonModule): string {
  const parts = file.replace(/\.py$/u, '').split('/');
  const segments = parts.at(-1) === '__init__' ? parts.slice(0, -1) : parts;
  return segments.slice(0, segments.length - module.split('.').length + 1).join('/');
}

function packageDirectories(
  imports: UnresolvedRequest['imports'],
  files: ModuleFiles,
): Map<string, Set<string>> {
  const directories = new Map<string, Set<string>>();
  function add(top: string, directory: string): void {
    if (files.isRegularPackage(directory)) {
      directories.set(top, new Set([...(directories.get(top) ?? []), directory]));
    }
  }
  for (const entry of imports.modules) {
    add(topPackage(entry.module), topDirectory(entry));
  }
  for (const { file, module } of imports.others ?? []) {
    if (file === `${module}/__init__.py` && !directories.has(module)) {
      add(module, module);
    }
  }
  return directories;
}

function rewiredPackages(imports: UnresolvedRequest['imports'], files: ModuleFiles): Set<string> {
  return new Set(
    imports.modules
      .filter(({ file }) => files.rewires(file))
      .map(({ module }) => topPackage(module)),
  );
}

function besideImporter(files: ModuleFiles, file: string, top: string): boolean {
  const parts = path.posix
    .dirname(file)
    .split('/')
    .filter((part) => part !== '.');
  return parts
    .map((_, index) => parts.slice(0, parts.length - index).join('/'))
    .concat('.')
    .some((directory) => files.hasModule(directory, top));
}

function relativeStart(file: string, level: number): string | undefined {
  const parts = path.posix
    .dirname(file)
    .split('/')
    .filter((part) => part !== '.');
  return level - 1 >= parts.length
    ? undefined
    : parts.slice(0, parts.length - (level - 1)).join('/');
}

function existsInProject(
  project: ProjectFiles,
  relative: string,
  parts: readonly string[],
): boolean {
  const missing = project.files.missingPart(relative, parts);
  if (missing === -1 || parts.slice(missing, missing + 1).some(isGeneratedModule)) {
    return true;
  }
  return missing === parts.length - 1 && project.buildsExtensions;
}

type ResolverState = {
  readonly environmentInstalled: boolean;
  readonly known: ReadonlySet<string>;
  readonly names: ReturnType<typeof declaredNames>;
  readonly stdlib: ReadonlySet<string>;
  readonly packages: ReturnType<typeof packageDirectories>;
  readonly rewired: ReturnType<typeof rewiredPackages>;
  readonly project: Parameters<typeof existsInProject>[0];
};

type ProbedRequest = UnresolvedRequest & { readonly importable: readonly string[] };

function resolverState({
  projectRoot,
  imports,
  scan,
  declared,
  importable,
}: ProbedRequest): ResolverState {
  const files = createModuleFiles(projectRoot);
  return {
    known: new Set([
      ...(scan.stdlib ?? []),
      ...ALWAYS_PRESENT,
      ...Object.keys(scan.modules ?? {}),
      ...importable,
      ...projectNames(imports),
    ]),
    environmentInstalled: Object.keys(scan.modules ?? {}).length > 0,
    names: declaredNames(projectRoot, declared),
    stdlib: new Set(scan.stdlib ?? []),
    packages: packageDirectories(imports, files),
    rewired: rewiredPackages(imports, files),
    project: { files, buildsExtensions: buildsExtensions(projectRoot) },
  };
}

function isKnownTop(state: ResolverState, file: string, top: string): boolean {
  return (
    !state.environmentInstalled ||
    state.known.has(top) ||
    isDeclared(state.names, top) ||
    besideImporter(state.project.files, file, top)
  );
}

function absoluteExists(state: ResolverState, file: string, name: string): boolean {
  const [top = '', ...rest] = name.split('.');
  if (!isKnownTop(state, file, top)) {
    return false;
  }
  const directories = state.packages.get(top);
  return (
    directories === undefined ||
    state.stdlib.has(top) ||
    state.rewired.has(top) ||
    [...directories].some((directory) => existsInProject(state.project, directory, rest))
  );
}

function relativeExists(
  state: ResolverState,
  file: string,
  { level, name }: { readonly level: number; readonly name: string },
): boolean {
  const start = relativeStart(file, level);
  return start === undefined || existsInProject(state.project, start, name.split('.'));
}

function resolverOf(
  request: ProbedRequest,
): (file: string, statement: ImportStatement, name: string) => boolean {
  const state = resolverState(request);
  const answers = new Map<string, boolean>();
  return (file, statement, name) => {
    const key = JSON.stringify([statement.level, path.posix.dirname(file), name]);
    const known = answers.get(key);
    if (known !== undefined) {
      return known;
    }
    const answer =
      statement.level === 0
        ? absoluteExists(state, file, name)
        : relativeExists(state, file, { level: statement.level, name });
    answers.set(key, answer);
    return answer;
  };
}

function specifier(statement: ImportStatement, name: string): string {
  return `${'.'.repeat(statement.level)}${name}`;
}

type NamedImport = {
  readonly file: string;
  readonly statement: ImportStatement;
  readonly name: string;
};

function finding(
  { file, statement, name }: NamedImport,
  manifest: DeclaredNames['manifest'],
): IngestedFinding {
  const spec = specifier(statement, name);
  const fix =
    statement.level > 0
      ? 'Fix the module path'
      : `Fix the module name, or install the package and list it in ${manifest}`;
  return {
    tool: 'dependencies',
    rule: UNRESOLVED_RULE,
    path: file,
    identity: `unresolved:${spec}`,
    classification: 'enforceable',
    ...(statement.line === undefined ? {} : { location: { line: statement.line } }),
    message: `Import ${spec} resolves to no module or package. ${fix}`,
  };
}

function namedImports(
  { file, kind }: { readonly file: string; readonly kind?: string },
  statements: readonly ImportStatement[],
): NamedImport[] {
  return statements
    .filter(
      (statement) =>
        isChecked(statement) && !(kind === 'test' && fieldOf(statement, 'local') === true),
    )
    .flatMap((statement) => dottedNames(statement).map((name) => ({ file, statement, name })));
}

export function unresolvedImportFindings({
  projectRoot,
  imports,
  scan,
  declared,
}: UnresolvedRequest): IngestedFinding[] {
  const { importable } = scan;
  if (importable === undefined) {
    return [];
  }
  const resolves = resolverOf({ projectRoot, imports, scan, declared, importable });
  const seen = new Set<string>();
  return checkedFiles(imports)
    .flatMap((checked) => namedImports(checked, imports.imports[checked.file] ?? []))
    .flatMap((named) => {
      const { file, statement, name } = named;
      const key = `${file}\0${specifier(statement, name)}`;
      if (seen.has(key) || resolves(file, statement, name)) {
        return [];
      }
      seen.add(key);
      return [finding(named, declared.manifest)];
    });
}
