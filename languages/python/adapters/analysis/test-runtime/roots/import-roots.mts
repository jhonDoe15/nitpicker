import path from 'node:path';
import { importedModules, longestKnownPrefix } from '../../python-coupling.mts';
import { EDGE_KINDS } from '../../../../../../shared/rules/test-runtime/classify.mts';
import { INIT } from '../pytest/constants.mts';
import { ancestorDirectories } from '../pytest/fixture-reach.mts';
import type {
  ImportStatement,
  ImportsByFile,
  OtherModule,
  PythonModule,
} from '../../typed/python-graph-types.mts';
import type { FileEdge, GraphEntry, Literals } from '../typed/runtime-types.mts';

type Known = ReadonlySet<string>;
type ImportRoots = {
  readonly beside: string | undefined;
  readonly added: readonly string[];
  readonly known: Known;
};
type TestImports = {
  readonly entries: readonly GraphEntry[];
  readonly imports: ImportsByFile;
  readonly literals: Literals;
};

function dottedName(file: string): string {
  return file
    .replace(/\.py$/u, '')
    .replace(/\/__init__$/u, '')
    .replaceAll('/', '.');
}

function importRootPrefix(file: string, packages: Known): string | undefined {
  const root = ancestorDirectories(file).find((directory) => !packages.has(directory)) ?? '.';
  return root === '.' ? undefined : dottedName(root);
}

function folderPrefix(folder: string, entries: readonly GraphEntry[]): string[] {
  return entries
    .filter(({ file }) => file.startsWith(`${folder}/`))
    .map(({ file, module }) => ({ module, inner: `.${dottedName(file.slice(folder.length + 1))}` }))
    .filter(({ module, inner }) => module.endsWith(inner))
    .map(({ module, inner }) => module.slice(0, -inner.length))
    .slice(0, 1);
}

function addedPrefixes(entries: readonly GraphEntry[], literals: Literals): string[] {
  const folders = new Set(Object.values(literals).flatMap(({ paths }) => paths));
  return [...folders].flatMap((folder) => folderPrefix(folder, entries));
}

function underPrefix(statement: ImportStatement, prefix: string): ImportStatement {
  return statement.module === null
    ? { ...statement, names: statement.names.map((name) => `${prefix}.${name}`) }
    : { ...statement, module: `${prefix}.${statement.module}` };
}

function rootedStatement(
  entry: PythonModule,
  single: ImportStatement,
  { beside, added, known }: ImportRoots,
): ImportStatement {
  function reaches(statement: ImportStatement, start: string): boolean {
    return importedModules(entry, statement, known).some(
      (target) => target?.startsWith(start) === true,
    );
  }
  function found(prefixes: readonly string[]): ImportStatement | undefined {
    return prefixes
      .map((prefix) => ({ start: `${prefix}.`, statement: underPrefix(single, prefix) }))
      .find(({ start, statement }) => reaches(statement, start))?.statement;
  }
  return (
    found(beside === undefined ? [] : [beside]) ??
    (reaches(single, '') ? single : (found(added) ?? single))
  );
}

function rootedStatements(
  entry: PythonModule,
  statements: readonly ImportStatement[],
  roots: ImportRoots,
): ImportStatement[] {
  return statements.flatMap((statement) =>
    statement.level === 0
      ? statement.names.map((name) =>
          rootedStatement(entry, { ...statement, names: [name] }, roots),
        )
      : [statement],
  );
}

export function importsSeenByTests({ entries, imports, literals }: TestImports): ImportsByFile {
  const packages = new Set(
    entries
      .filter(({ file }) => path.posix.basename(file) === INIT)
      .map(({ file }) => path.posix.dirname(file)),
  );
  const known = new Set(entries.map(({ module }) => module));
  const added = addedPrefixes(entries, literals);
  return {
    ...imports,
    ...Object.fromEntries(
      entries.flatMap((entry): [string, ImportStatement[]][] => {
        const statements = imports[entry.file];
        const beside = importRootPrefix(entry.file, packages);
        return statements === undefined || entry.production
          ? []
          : [[entry.file, rootedStatements(entry, statements, { beside, added, known })]];
      }),
    ),
  };
}

export function namedEdges({
  entries,
  others,
  literals,
}: {
  readonly entries: readonly GraphEntry[];
  readonly others: readonly OtherModule[];
  readonly literals: Literals;
}): FileEdge[] {
  const known = new Set(entries.map(({ module }) => module));
  const added = addedPrefixes(entries, literals);
  function targetOf(name: string): string | undefined {
    return (
      longestKnownPrefix(name, known) ??
      added
        .map((prefix) => ({ prefix, target: longestKnownPrefix(`${prefix}.${name}`, known) }))
        .find(({ prefix, target }) => target?.startsWith(`${prefix}.`) === true)?.target
    );
  }
  return others.flatMap(({ file, module }) =>
    (literals[file]?.strings ?? []).flatMap((name) => {
      const target = targetOf(name);
      return target === undefined
        ? []
        : [{ source: module, target, kind: EDGE_KINDS.RUNTIME, dynamic: true }];
    }),
  );
}
