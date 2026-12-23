import type TypeScript from 'typescript';
import { resolveModuleSpecifier as untypedResolve } from '../../../../modules/module-resolution.mts';
import { ts } from '../../typed/typescript-views.mts';
import { readTextFile } from '../support/file-reads.mts';
import { readStamped, scriptKindOf, type StampedCache } from '../support/typed-sources.mts';

type Source = TypeScript.SourceFile;
type Body = TypeScript.Block | TypeScript.Expression;
export type Found = { readonly source: Source; readonly body: Body | null };
type Resolution = { readonly kind: string; readonly path?: string };

const resolveModuleSpecifier: (written: string, containingFile: string) => Resolution =
  untypedResolve;
export const MAX_DEPTH = 8;
const sourceCache: StampedCache<Source> = new Map();

export function parsedSource(file: string, text: string): Source {
  return ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, scriptKindOf(file));
}

function sourceOfFile(file: string): Source {
  const read = readTextFile(file);
  return parsedSource(file, read.kind === 'read' ? read.text : '');
}

export function plain(expression: TypeScript.Expression): TypeScript.Expression {
  const chain = [expression];
  for (const current of chain) {
    if (
      ts.isParenthesizedExpression(current) ||
      ts.isAsExpression(current) ||
      ts.isSatisfiesExpression(current) ||
      ts.isNonNullExpression(current) ||
      ts.isTypeAssertionExpression(current)
    ) {
      chain.push(current.expression);
    }
  }
  return chain.at(-1) ?? expression;
}

function bodyOf(fn: TypeScript.FunctionLikeDeclaration): Body | null {
  const isAsync = ts.getCombinedModifierFlags(fn) & ts.ModifierFlags.Async;
  return isAsync || fn.asteriskToken !== undefined ? null : (fn.body ?? null);
}

function functionBodyOfValue(value: TypeScript.Expression): Body | null {
  const inner = plain(value);
  return ts.isArrowFunction(inner) || ts.isFunctionExpression(inner) ? bodyOf(inner) : null;
}

function declared(source: Source, name: string): Body | null | undefined {
  for (const statement of source.statements) {
    if (ts.isFunctionDeclaration(statement) && statement.name?.text === name) {
      return bodyOf(statement);
    }
    if (ts.isVariableStatement(statement)) {
      const isConst = (statement.declarationList.flags & ts.NodeFlags.Const) !== 0;
      const found = statement.declarationList.declarations.find(
        (each) => ts.isIdentifier(each.name) && each.name.text === name,
      );
      if (found !== undefined && isConst && found.initializer !== undefined) {
        return functionBodyOfValue(found.initializer);
      }
    }
  }
  return undefined;
}

function imported(source: Source, name: string): readonly [string, string] | undefined {
  for (const statement of source.statements.filter(ts.isImportDeclaration)) {
    const clause = statement.importClause;
    const from = (statement.moduleSpecifier as TypeScript.StringLiteral).text;
    if (clause?.name?.text === name) {
      return [from, 'default'];
    }
    const bindings = clause?.namedBindings;
    const found =
      bindings !== undefined && ts.isNamedImports(bindings)
        ? bindings.elements.find((each) => each.name.text === name)
        : undefined;
    if (found !== undefined) {
      return [from, (found.propertyName ?? found.name).text];
    }
  }
  return undefined;
}

function inModule(source: Source, name: string): Found | undefined {
  const body = declared(source, name);
  return body === undefined ? undefined : { source, body };
}

export function functionNamed(source: Source, name: string, depth: number): Found | undefined {
  if (depth > MAX_DEPTH) {
    return undefined;
  }
  const local = inModule(source, name);
  if (local !== undefined) {
    return local;
  }
  const from = imported(source, name);
  return from === undefined ? undefined : fromFile(source, from, depth + 1);
}

function fromFile(
  source: Source,
  [specifier, name]: readonly [string, string],
  depth: number,
): Found | undefined {
  const target = resolveModuleSpecifier(specifier, source.fileName);
  if (target.kind !== 'file' || target.path === undefined) {
    return undefined;
  }
  const module = readStamped(sourceCache, target.path, sourceOfFile);
  return module === undefined ? undefined : exported(module, name, depth);
}

function defaultExport(source: Source, depth: number): Found | undefined {
  for (const statement of source.statements) {
    if (
      ts.isFunctionDeclaration(statement) &&
      ts.getCombinedModifierFlags(statement) & ts.ModifierFlags.Default
    ) {
      return { source, body: bodyOf(statement) };
    }
    if (ts.isExportAssignment(statement) && !statement.isExportEquals) {
      const value = plain(statement.expression);
      return ts.isIdentifier(value)
        ? functionNamed(source, value.text, depth)
        : { source, body: functionBodyOfValue(value) };
    }
  }
  return undefined;
}

function reExported(source: Source, name: string, depth: number): Found | undefined | null {
  for (const statement of source.statements.filter(ts.isExportDeclaration)) {
    const clause = statement.exportClause;
    const found =
      clause !== undefined && ts.isNamedExports(clause)
        ? clause.elements.find((each) => each.name.text === name)
        : undefined;
    if (found !== undefined) {
      const local = (found.propertyName ?? found.name).text;
      const from = statement.moduleSpecifier as TypeScript.StringLiteral | undefined;
      return from === undefined
        ? functionNamed(source, local, depth + 1)
        : fromFile(source, [from.text, local], depth + 1);
    }
  }
  return null;
}

function exported(source: Source, name: string, depth: number): Found | undefined {
  if (depth > MAX_DEPTH) {
    return undefined;
  }
  const byDefault = name === 'default' ? defaultExport(source, depth) : undefined;
  if (byDefault !== undefined) {
    return byDefault;
  }
  const listed = reExported(source, name, depth);
  if (listed !== null) {
    return listed;
  }
  const local = inModule(source, name);
  if (local !== undefined) {
    return local;
  }
  for (const statement of source.statements.filter(ts.isExportDeclaration)) {
    const from = statement.moduleSpecifier as TypeScript.StringLiteral | undefined;
    if (statement.exportClause === undefined && from !== undefined) {
      const found = fromFile(source, [from.text, name], depth + 1);
      if (found !== undefined) {
        return found;
      }
    }
  }
  return undefined;
}
