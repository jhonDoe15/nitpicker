import type TypeScript from 'typescript';
import { resolveModuleSpecifier as untypedResolve } from '../../../../modules/module-resolution.mts';
import { depthFirst } from '../../typed/node-views.mts';
import { ts, untypedExpression } from '../../typed/typescript-views.mts';
import { parsedFile, readStamped, type StampedCache } from '../support/typed-sources.mts';

type Source = TypeScript.SourceFile;
type Callable = TypeScript.FunctionLikeDeclaration;
type Declared = { readonly callable: Callable | undefined };
export type Found = Declared & { readonly source: Source };
type Resolution = { readonly kind: string; readonly path?: string };
type Place = { readonly source: Source; readonly name: string; readonly depth: number };
type Lookup =
  | (Place & { readonly scope: 'module' | 'exports' })
  | (Place & { readonly scope: 'file'; readonly specifier: string });
type FileLookup = Extract<Lookup, { readonly scope: 'file' }>;
type Candidate = Found | Lookup;

const resolveModuleSpecifier: (written: string, containingFile: string) => Resolution =
  untypedResolve;
export const MAX_DEPTH = 8;
const DEFAULT_EXPORT = 'default';
const MODULE = 'module';
const sourceCache: StampedCache<Source | undefined> = new Map();

function plainCallable(fn: Callable): Callable | undefined {
  const isAsync = (ts.getCombinedModifierFlags(fn) & ts.ModifierFlags.Async) !== 0;
  return isAsync || fn.asteriskToken !== undefined || fn.body === undefined ? undefined : fn;
}

function callableValue(value: TypeScript.Expression): Callable | undefined {
  const inner = untypedExpression(value);
  return ts.isArrowFunction(inner) || ts.isFunctionExpression(inner)
    ? plainCallable(inner)
    : undefined;
}

function modifiersOf(statement: TypeScript.Statement): readonly TypeScript.SyntaxKind[] {
  const modifiers = ts.canHaveModifiers(statement) ? ts.getModifiers(statement) : undefined;
  return (modifiers ?? []).map(({ kind }) => kind);
}

function isNamedExport(statement: TypeScript.Statement): boolean {
  const modifiers = modifiersOf(statement);
  return (
    modifiers.includes(ts.SyntaxKind.ExportKeyword) &&
    !modifiers.includes(ts.SyntaxKind.DefaultKeyword)
  );
}

function declaredFunction(
  statement: TypeScript.FunctionDeclaration,
  name: string,
): Declared | undefined {
  return statement.name?.text === name && statement.body !== undefined
    ? { callable: plainCallable(statement) }
    : undefined;
}

function declaredBy(statement: TypeScript.Statement, name: string): Declared | undefined {
  if (ts.isFunctionDeclaration(statement)) {
    return declaredFunction(statement, name);
  }
  if (
    !ts.isVariableStatement(statement) ||
    (statement.declarationList.flags & ts.NodeFlags.Const) === 0
  ) {
    return undefined;
  }
  const initializer = statement.declarationList.declarations.find(
    (each) => ts.isIdentifier(each.name) && each.name.text === name,
  )?.initializer;
  return initializer === undefined ? undefined : { callable: callableValue(initializer) };
}

function declaredIn(
  { source, name }: Place,
  statements: readonly TypeScript.Statement[],
): readonly Found[] {
  for (const statement of statements) {
    const declared = declaredBy(statement, name);
    if (declared !== undefined) {
      return [{ source, ...declared }];
    }
  }
  return [];
}

function fromModuleOf(
  statement: TypeScript.ImportDeclaration | TypeScript.ExportDeclaration,
  { source, name, depth }: Place,
): readonly FileLookup[] {
  return [statement.moduleSpecifier]
    .filter((specifier) => specifier !== undefined)
    .filter(ts.isStringLiteral)
    .map(({ text }) => ({ scope: 'file', source, name, depth: depth + 1, specifier: text }));
}

function namedImport(
  bindings: TypeScript.NamedImportBindings | undefined,
  name: string,
): string | undefined {
  const elements = bindings !== undefined && ts.isNamedImports(bindings) ? bindings.elements : [];
  const found = elements.find((each) => each.name.text === name);
  return found === undefined ? undefined : (found.propertyName ?? found.name).text;
}

function importedName(
  clause: TypeScript.ImportClause | undefined,
  name: string,
): string | undefined {
  return clause?.name?.text === name ? DEFAULT_EXPORT : namedImport(clause?.namedBindings, name);
}

function moduleCandidates(place: Place): readonly Candidate[] {
  const local = declaredIn(place, place.source.statements);
  return local.length > 0
    ? local
    : place.source.statements.filter(ts.isImportDeclaration).flatMap((statement) => {
        const name = importedName(statement.importClause, place.name);
        return name === undefined ? [] : fromModuleOf(statement, { ...place, name });
      });
}

function assignedDefault({ expression }: TypeScript.ExportAssignment, place: Place): Candidate {
  const value = untypedExpression(expression);
  return ts.isIdentifier(value)
    ? { ...place, scope: MODULE, name: value.text }
    : { source: place.source, callable: callableValue(value) };
}

function defaultCandidates(place: Place): readonly Candidate[] {
  return place.source.statements.flatMap((statement): readonly Candidate[] => {
    if (ts.isFunctionDeclaration(statement)) {
      return modifiersOf(statement).includes(ts.SyntaxKind.DefaultKeyword)
        ? [{ source: place.source, callable: plainCallable(statement) }]
        : [];
    }
    return ts.isExportAssignment(statement) && statement.isExportEquals !== true
      ? [assignedDefault(statement, place)]
      : [];
  });
}

function listedCandidates(
  statement: TypeScript.ExportDeclaration,
  place: Place,
): readonly Candidate[] {
  const clause = statement.exportClause;
  const elements = clause !== undefined && ts.isNamedExports(clause) ? clause.elements : [];
  const found = elements.find((each) => each.name.text === place.name);
  if (found === undefined) {
    return [];
  }
  const local = { ...place, name: (found.propertyName ?? found.name).text };
  return statement.moduleSpecifier === undefined
    ? [{ ...local, scope: MODULE, depth: place.depth + 1 }]
    : fromModuleOf(statement, local);
}

function namedCandidates(place: Place): readonly Candidate[] {
  const { statements } = place.source;
  const exports = statements.filter(ts.isExportDeclaration);
  const listed = exports.flatMap((statement) => listedCandidates(statement, place));
  if (listed.length > 0) {
    return listed;
  }
  const local = declaredIn(place, statements.filter(isNamedExport));
  return local.length > 0
    ? local
    : exports
        .filter(({ exportClause }) => exportClause === undefined)
        .flatMap((statement) => fromModuleOf(statement, place));
}

function candidatesIn(lookup: Exclude<Lookup, FileLookup>): readonly Candidate[] {
  if (lookup.depth > MAX_DEPTH) {
    return [];
  }
  if (lookup.scope === MODULE) {
    return moduleCandidates(lookup);
  }
  const byDefault = lookup.name === DEFAULT_EXPORT ? defaultCandidates(lookup) : [];
  return [...byDefault, ...namedCandidates(lookup)];
}

function isLookup(candidate: Candidate): candidate is Lookup {
  return 'scope' in candidate;
}

export function functionNamed(source: Source, name: string, depth: number): Found | undefined {
  const seen = new Set<string>();
  function exportsOf(lookup: FileLookup): readonly Candidate[] {
    const target = resolveModuleSpecifier(lookup.specifier, lookup.source.fileName);
    const asked = `${target.path ?? ''}\0${lookup.name}`;
    if (target.kind !== 'file' || target.path === undefined || seen.has(asked)) {
      return [];
    }
    seen.add(asked);
    const module = readStamped(sourceCache, target.path, parsedFile);
    return [module]
      .filter((source) => source !== undefined)
      .map((source) => ({ ...lookup, scope: 'exports', source }));
  }
  function next(candidate: Candidate): readonly Candidate[] {
    return [candidate]
      .filter(isLookup)
      .flatMap((lookup) => (lookup.scope === 'file' ? exportsOf(lookup) : candidatesIn(lookup)));
  }
  for (const candidate of depthFirst<Candidate>({ scope: MODULE, source, name, depth }, next)) {
    if ('callable' in candidate) {
      return candidate;
    }
  }
  return undefined;
}
