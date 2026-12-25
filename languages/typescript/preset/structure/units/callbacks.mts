import type TypeScript from 'typescript';
import { parentOf, typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import type { FunctionLike } from './function-unit-types.mts';

const ts = typescriptApi();

const ERROR_HANDLER_PARAMETERS = 4;
const LIST_REDUCERS = new Set(['reduce', 'reduceRight']);
const LIST_CALLS = new Set([
  'forEach',
  'map',
  'flatMap',
  'filter',
  'some',
  'every',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
  ...LIST_REDUCERS,
]);
const TYPED_FILE = /\.(?:ts|tsx|mts|cts)$/u;

type Names = {
  readonly localTypes: ReadonlySet<string>;
  readonly nextFunctions: ReadonlySet<string>;
  readonly expressNamespaces: ReadonlySet<string>;
};

type Surroundings = {
  readonly declared: TypeScript.TypeNode | undefined;
  readonly checked: readonly TypeScript.TypeNode[];
};

function expressImports(statements: readonly TypeScript.Statement[]): TypeScript.ImportClause[] {
  return statements.flatMap((statement) =>
    ts.isImportDeclaration(statement) &&
    ts.isStringLiteral(statement.moduleSpecifier) &&
    statement.moduleSpecifier.text === 'express' &&
    statement.importClause !== undefined
      ? [statement.importClause]
      : [],
  );
}

function localTypeNames(sourceFile: TypeScript.SourceFile): Set<string> {
  const names = new Set<string>();
  function visit(node: TypeScript.Node): void {
    if (ts.isTypeAliasDeclaration(node) || ts.isInterfaceDeclaration(node)) {
      names.add(node.name.text);
    }
    ts.forEachChild(node, visit);
  }
  visit(sourceFile);
  return names;
}

function namespaceNames({ name, namedBindings }: TypeScript.ImportClause): string[] {
  const whole = name === undefined ? [] : [name.text];
  return namedBindings !== undefined && ts.isNamespaceImport(namedBindings)
    ? [...whole, namedBindings.name.text]
    : whole;
}

function nextFunctionNames({ namedBindings }: TypeScript.ImportClause): string[] {
  if (namedBindings === undefined || !ts.isNamedImports(namedBindings)) {
    return [];
  }
  return namedBindings.elements
    .filter(({ propertyName, name }) => (propertyName ?? name).text === 'NextFunction')
    .map(({ name }) => name.text);
}

function namesOf(sourceFile: TypeScript.SourceFile): Names {
  const clauses = expressImports([...sourceFile.statements]);
  return {
    localTypes: localTypeNames(sourceFile),
    nextFunctions: new Set(clauses.flatMap(nextFunctionNames)),
    expressNamespaces: new Set(clauses.flatMap(namespaceNames)),
  };
}

function isNextFunction(written: TypeScript.TypeNode, names: Names): boolean {
  if (!ts.isTypeReferenceNode(written)) {
    return false;
  }
  const { typeName } = written;
  if (ts.isIdentifier(typeName)) {
    return names.nextFunctions.has(typeName.text);
  }
  const { left, right } = typeName;
  return (
    right.text === 'NextFunction' && ts.isIdentifier(left) && names.expressNamespaces.has(left.text)
  );
}

function writtenParts(written: TypeScript.TypeNode): readonly TypeScript.TypeNode[] {
  if (ts.isParenthesizedTypeNode(written)) {
    return [written.type];
  }
  return ts.isUnionTypeNode(written) || ts.isIntersectionTypeNode(written) ? written.types : [];
}

function declaredHere(written: TypeScript.TypeNode, names: Names): boolean {
  if (ts.isTypeReferenceNode(written)) {
    return ts.isIdentifier(written.typeName) && names.localTypes.has(written.typeName.text);
  }
  return (
    ts.isFunctionTypeNode(written) ||
    ts.isConstructorTypeNode(written) ||
    ts.isTypeLiteralNode(written)
  );
}

function changeable(written: TypeScript.TypeNode, names: Names): boolean {
  const pending = [written];
  for (const type of pending) {
    if (declaredHere(type, names)) {
      return true;
    }
    for (const part of writtenParts(type)) {
      pending.push(part);
    }
  }
  return false;
}

function leftToSurroundings({ parameters }: FunctionLike): boolean {
  return passed(parameters).every(
    ({ type, initializer, dotDotDotToken }) =>
      type === undefined && initializer === undefined && dotDotDotToken === undefined,
  );
}

function passed(
  parameters: TypeScript.NodeArray<TypeScript.ParameterDeclaration>,
): TypeScript.ParameterDeclaration[] {
  return parameters.filter(({ name }) => !(ts.isIdentifier(name) && name.text === 'this'));
}

function isWrapper(node: TypeScript.Node): boolean {
  return [
    ts.SyntaxKind.ParenthesizedExpression,
    ts.SyntaxKind.AsExpression,
    ts.SyntaxKind.SatisfiesExpression,
    ts.SyntaxKind.NonNullExpression,
    ts.SyntaxKind.TypeAssertionExpression,
  ].includes(node.kind);
}

function writtenOn(wrapper: TypeScript.Node): TypeScript.TypeNode[] {
  return ts.isAsExpression(wrapper) || ts.isSatisfiesExpression(wrapper) ? [wrapper.type] : [];
}

function outermost(node: TypeScript.Node): {
  top: TypeScript.Node;
  checked: TypeScript.TypeNode[];
} {
  const checked: TypeScript.TypeNode[] = [];
  const chain = [node];
  let top = node;
  for (const current of chain) {
    top = current;
    const parent = parentOf(current);
    if (parent !== undefined && isWrapper(parent)) {
      chain.push(parent);
      for (const written of writtenOn(parent)) {
        checked.push(written);
      }
    }
  }
  return { top, checked };
}

function isMethodOfObject(node: FunctionLike): boolean {
  return ts.isMethodDeclaration(node) && ts.isObjectLiteralExpression(node.parent);
}

function isJsxValue(node: TypeScript.Node): boolean {
  const holder = parentOf(node);
  return (
    ts.isJsxExpression(node) &&
    holder !== undefined &&
    (ts.isJsxAttribute(holder) || ts.isJsxElement(holder) || ts.isJsxFragment(holder))
  );
}

function isCallLike(
  node: TypeScript.Node,
): node is TypeScript.CallExpression | TypeScript.NewExpression {
  return ts.isCallExpression(node) || ts.isNewExpression(node);
}

function isCheckedDefaultExport(node: TypeScript.Node): boolean {
  return ts.isExportAssignment(node) && writtenOn(node.expression).length > 0;
}

function handedOver(parent: TypeScript.Node, top: TypeScript.Node): boolean {
  if (isCallLike(parent)) {
    return parent.expression !== top;
  }
  if (ts.isArrayLiteralExpression(parent)) {
    return isCallLike(parent.parent);
  }
  return (
    isCheckedDefaultExport(parent) ||
    isJsxValue(parent) ||
    (ts.isPropertyAssignment(parent) && parent.initializer === top)
  );
}

function holds(
  parent: TypeScript.Node,
  top: TypeScript.Node,
): parent is TypeScript.VariableDeclaration | TypeScript.PropertyDeclaration {
  return (
    (ts.isVariableDeclaration(parent) || ts.isPropertyDeclaration(parent)) &&
    parent.initializer === top
  );
}

function surroundingsOf(node: FunctionLike): Surroundings | undefined {
  if (isMethodOfObject(node)) {
    return { declared: undefined, checked: [] };
  }
  if (!(ts.isArrowFunction(node) || ts.isFunctionExpression(node))) {
    return undefined;
  }
  const { top, checked } = outermost(node);
  const parent = top.parent;
  if (holds(parent, top)) {
    const typed = parent.type !== undefined || checked.length > 0;
    return typed ? { declared: parent.type, checked } : undefined;
  }
  return handedOver(parent, top) ? { declared: undefined, checked } : undefined;
}

function memberName(callee: TypeScript.Expression): string | undefined {
  if (ts.isPropertyAccessExpression(callee)) {
    return callee.name.text;
  }
  const key = ts.isElementAccessExpression(callee) ? callee.argumentExpression : undefined;
  return key !== undefined && ts.isStringLiteralLike(key) ? key.text : undefined;
}

function isArgumentOf(node: FunctionLike, methods: ReadonlySet<string>): boolean {
  const { top } = outermost(node);
  const call = parentOf(top);
  if (call === undefined || !ts.isCallExpression(call) || call.expression === top) {
    return false;
  }
  const name = memberName(call.expression);
  return name !== undefined && methods.has(name);
}

export function isListCallback(node: FunctionLike): boolean {
  return isArgumentOf(node, LIST_CALLS);
}

function endsInNext({ parameters }: FunctionLike, names: Names): boolean {
  const list = passed(parameters);
  const last = list.at(-1)?.type;
  return (
    list.length === ERROR_HANDLER_PARAMETERS && last !== undefined && isNextFunction(last, names)
  );
}

export function signatureFixes(
  sourceFile: TypeScript.SourceFile,
  filename: string,
): (node: FunctionLike) => boolean {
  if (!TYPED_FILE.test(filename)) {
    return (node) =>
      passed(node.parameters).length === ERROR_HANDLER_PARAMETERS &&
      isArgumentOf(node, LIST_REDUCERS);
  }
  const names = namesOf(sourceFile);
  return (node) => {
    if (endsInNext(node, names)) {
      return true;
    }
    const around = surroundingsOf(node);
    if (around === undefined) {
      return false;
    }
    const written = [
      ...(around.declared === undefined ? [] : [around.declared]),
      ...around.checked,
    ];
    if (written.some((type) => changeable(type, names))) {
      return false;
    }
    return (
      leftToSurroundings(node) ||
      (around.declared !== undefined && ts.isTypeReferenceNode(around.declared))
    );
  };
}
