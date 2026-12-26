import type TypeScript from 'typescript';
import { childrenOf, typescriptApi } from '../../../../typed/typescript-program.mts';
import { chainEnd, depthFirst } from '../../../../../../../shared/traversal.mts';

const ts = typescriptApi();
const CHANGING_METHODS = new Set([
  'copyWithin',
  'fill',
  'pop',
  'reverse',
  'shift',
  'sort',
  'splice',
  'unshift',
]);
const READING_OPERATORS = new Set([
  ts.SyntaxKind.EqualsEqualsEqualsToken,
  ts.SyntaxKind.ExclamationEqualsEqualsToken,
  ts.SyntaxKind.EqualsEqualsToken,
  ts.SyntaxKind.ExclamationEqualsToken,
]);
const CHOOSING_OPERATORS = new Set([
  ts.SyntaxKind.AmpersandAmpersandToken,
  ts.SyntaxKind.BarBarToken,
]);

export type ConstantReader = {
  readonly sourceFile: TypeScript.SourceFile;
  readonly unwrapped: (node: TypeScript.Expression) => TypeScript.Expression;
  readonly isOnlyRead: (node: TypeScript.Expression) => boolean;
  readonly valueOf: (node: TypeScript.Expression) => TypeScript.Expression;
  readonly iterated: (node: TypeScript.Expression) => TypeScript.Expression | undefined;
};

function innerExpression(node: TypeScript.Expression): TypeScript.Expression | undefined {
  return ts.isParenthesizedExpression(node) ||
    ts.isAsExpression(node) ||
    ts.isNonNullExpression(node) ||
    ts.isSatisfiesExpression(node)
    ? node.expression
    : undefined;
}

function unwrapped(node: TypeScript.Expression): TypeScript.Expression {
  return chainEnd(node, innerExpression);
}

function isAssignment(kind: TypeScript.SyntaxKind): boolean {
  return kind >= ts.SyntaxKind.FirstAssignment && kind <= ts.SyntaxKind.LastAssignment;
}

function accessAround(node: TypeScript.Expression): TypeScript.Expression | undefined {
  const { parent } = node;
  return (ts.isPropertyAccessExpression(parent) || ts.isElementAccessExpression(parent)) &&
    parent.expression === node
    ? parent
    : undefined;
}

function isWritten(part: TypeScript.Expression): boolean {
  const access = chainEnd(part, accessAround);
  const { parent } = access;
  return (
    ts.isDeleteExpression(parent) ||
    ts.isPostfixUnaryExpression(parent) ||
    (ts.isPrefixUnaryExpression(parent) && parent.operator !== ts.SyntaxKind.ExclamationToken) ||
    (ts.isBinaryExpression(parent) &&
      parent.left === access &&
      isAssignment(parent.operatorToken.kind))
  );
}

function onlyCompares(name: TypeScript.Identifier, parent: TypeScript.BinaryExpression): boolean {
  const { kind } = parent.operatorToken;
  return READING_OPERATORS.has(kind) || (parent.left === name && CHOOSING_OPERATORS.has(kind));
}

function onlyDeclares(
  name: TypeScript.Identifier,
  { name: declared }: TypeScript.VariableDeclaration,
): boolean {
  return declared === name || !ts.isIdentifier(declared);
}

function onlyTests(name: TypeScript.Identifier): boolean {
  const { parent } = name;
  return (
    ts.isPrefixUnaryExpression(parent) ||
    ts.isIfStatement(parent) ||
    ts.isSpreadElement(parent) ||
    (ts.isConditionalExpression(parent) && parent.condition === name)
  );
}

function onlyReads(name: TypeScript.Identifier): boolean {
  const { parent } = name;
  if (ts.isPropertyAccessExpression(parent)) {
    return !(CHANGING_METHODS.has(parent.name.text) || isWritten(parent));
  }
  if (ts.isElementAccessExpression(parent)) {
    return parent.expression !== name || !isWritten(parent);
  }
  if (ts.isBinaryExpression(parent)) {
    return onlyCompares(name, parent);
  }
  return ts.isVariableDeclaration(parent) ? onlyDeclares(name, parent) : onlyTests(name);
}

function checkerOf(sourceFile: TypeScript.SourceFile): TypeScript.TypeChecker {
  const options = { noLib: true, noResolve: true, allowJs: true, types: [] };
  const host: TypeScript.CompilerHost = {
    getSourceFile: () => sourceFile,
    getDefaultLibFileName: () => '',
    writeFile: () => undefined,
    getCurrentDirectory: () => '',
    getCanonicalFileName: (name) => name,
    useCaseSensitiveFileNames: () => true,
    getNewLine: () => '\n',
    fileExists: (name) => name === sourceFile.fileName,
    readFile: () => undefined,
  };
  return ts.createProgram([sourceFile.fileName], options, host).getTypeChecker();
}

function symbolOf(
  checker: TypeScript.TypeChecker,
  name: TypeScript.Identifier,
): TypeScript.Symbol | undefined {
  return ts.isShorthandPropertyAssignment(name.parent)
    ? checker.getShorthandAssignmentValueSymbol(name.parent)
    : checker.getSymbolAtLocation(name);
}

function constantOf(
  checker: TypeScript.TypeChecker,
  node: TypeScript.Expression,
): TypeScript.VariableDeclaration | undefined {
  const declaration = ts.isIdentifier(node) ? symbolOf(checker, node)?.valueDeclaration : undefined;
  return declaration !== undefined &&
    ts.isVariableDeclaration(declaration) &&
    ts.isIdentifier(declaration.name) &&
    (ts.getCombinedNodeFlags(declaration) & ts.NodeFlags.Const) !== 0
    ? declaration
    : undefined;
}

function constantValue(
  checker: TypeScript.TypeChecker,
  node: TypeScript.Expression,
): TypeScript.Expression {
  const seen = new Set<TypeScript.Node>();
  return chainEnd(unwrapped(node), (current) => {
    const initializer = constantOf(checker, current)?.initializer;
    if (initializer === undefined || seen.has(initializer)) {
      return undefined;
    }
    seen.add(initializer);
    return unwrapped(initializer);
  });
}

export function constantReader(source: string, file: string): ConstantReader {
  const sourceFile = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
  const checker = checkerOf(sourceFile);
  const names = [...depthFirst<TypeScript.Node>(sourceFile, childrenOf)].filter(ts.isIdentifier);
  return {
    sourceFile,
    unwrapped,
    valueOf: (node) => constantValue(checker, node),
    isOnlyRead: (node) => {
      const name = unwrapped(node);
      const symbol = ts.isIdentifier(name) ? symbolOf(checker, name) : undefined;
      return names
        .filter((other) => symbol !== undefined && other.text === symbol.name)
        .filter((other) => symbolOf(checker, other) === symbol)
        .every(onlyReads);
    },
    iterated: (node) => {
      const loop = constantOf(checker, unwrapped(node))?.parent.parent;
      return loop !== undefined && ts.isForOfStatement(loop)
        ? unwrapped(loop.expression)
        : undefined;
    },
  };
}
