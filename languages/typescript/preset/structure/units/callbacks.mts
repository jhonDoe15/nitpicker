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
  const visit = (node: TypeScript.Node): void => {
    if (ts.isTypeAliasDeclaration(node) || ts.isInterfaceDeclaration(node)) {
      names.add(node.name.text);
    }
    ts.forEachChild(node, visit);
  };
  visit(sourceFile);
  return names;
}

function namesOf(sourceFile: TypeScript.SourceFile): Names {
  const nextFunctions = new Set<string>();
  const expressNamespaces = new Set<string>();
  for (const { name, namedBindings } of expressImports([...sourceFile.statements])) {
    if (name !== undefined) {
      expressNamespaces.add(name.text);
    }
    if (namedBindings !== undefined && ts.isNamespaceImport(namedBindings)) {
      expressNamespaces.add(namedBindings.name.text);
    }
    if (namedBindings !== undefined && ts.isNamedImports(namedBindings)) {
      for (const { propertyName, name: local } of namedBindings.elements) {
        if ((propertyName ?? local).text === 'NextFunction') {
          nextFunctions.add(local.text);
        }
      }
    }
  }
  return { localTypes: localTypeNames(sourceFile), nextFunctions, expressNamespaces };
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

function changeable(written: TypeScript.TypeNode, names: Names): boolean {
  if (ts.isFunctionTypeNode(written) || ts.isConstructorTypeNode(written)) {
    return true;
  }
  if (ts.isParenthesizedTypeNode(written)) {
    return changeable(written.type, names);
  }
  if (ts.isUnionTypeNode(written) || ts.isIntersectionTypeNode(written)) {
    return written.types.some((member) => changeable(member, names));
  }
  if (ts.isTypeReferenceNode(written)) {
    return ts.isIdentifier(written.typeName) && names.localTypes.has(written.typeName.text);
  }
  return ts.isTypeLiteralNode(written);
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

function outermost(node: TypeScript.Node): {
  top: TypeScript.Node;
  checked: TypeScript.TypeNode[];
} {
  const checked: TypeScript.TypeNode[] = [];
  let top = node;
  let parent = parentOf(top);
  while (
    parent !== undefined &&
    (ts.isParenthesizedExpression(parent) ||
      ts.isAsExpression(parent) ||
      ts.isSatisfiesExpression(parent) ||
      ts.isNonNullExpression(parent) ||
      ts.isTypeAssertionExpression(parent))
  ) {
    if (ts.isAsExpression(parent) || ts.isSatisfiesExpression(parent)) {
      checked.push(parent.type);
    }
    top = parent;
    parent = parentOf(top);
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

function surroundingsOf(node: FunctionLike): Surroundings | undefined {
  if (isMethodOfObject(node)) {
    return { declared: undefined, checked: [] };
  }
  if (!ts.isArrowFunction(node) && !ts.isFunctionExpression(node)) {
    return undefined;
  }
  const { top, checked } = outermost(node);
  const parent = parentOf(top);
  if (parent === undefined) {
    return undefined;
  }
  if (ts.isCallExpression(parent) || ts.isNewExpression(parent)) {
    return parent.expression === top ? undefined : { declared: undefined, checked };
  }
  if (isJsxValue(parent) || (ts.isPropertyAssignment(parent) && parent.initializer === top)) {
    return { declared: undefined, checked };
  }
  if (
    (ts.isVariableDeclaration(parent) || ts.isPropertyDeclaration(parent)) &&
    parent.initializer === top
  ) {
    return { declared: parent.type, checked };
  }
  return undefined;
}

function isArgumentOf(node: FunctionLike, methods: ReadonlySet<string>): boolean {
  const { top } = outermost(node);
  const call = parentOf(top);
  return (
    call !== undefined &&
    ts.isCallExpression(call) &&
    call.expression !== top &&
    ts.isPropertyAccessExpression(call.expression) &&
    methods.has(call.expression.name.text)
  );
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
