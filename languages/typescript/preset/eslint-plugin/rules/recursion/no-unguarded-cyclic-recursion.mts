import type TypeScript from 'typescript';
import { typedProgramRule, type ProgramFinding } from '../program-rules/typed-program-rule.mts';
import { descendantsOf, ts } from '../typed/typescript-views.mts';
import { stepOf, unwrap } from './cyclic-steps.mts';

type Checker = TypeScript.TypeChecker;
type Finding = {
  readonly call: TypeScript.CallExpression;
  readonly name: string;
  readonly via: string;
};

const GUARD_NAME = new RegExp(
  'depth|level|seen|visited|visiting|stack|memo|cache|limit|remaining|budget|ttl',
  'iu',
);
const GUARD_TYPES = new Set(['Set', 'WeakSet', 'Map', 'WeakMap', 'ReadonlySet', 'ReadonlyMap']);
const SYNTAX_PACKAGES = new RegExp(
  'node_modules/(?:typescript/lib/typescript\\.d\\.ts|@typescript-eslint/|@types/estree/|' +
    'estree/|eslint/|@babel/|acorn/)',
  'u',
);

type Named = {
  readonly fn: TypeScript.FunctionLikeDeclaration;
  readonly body: TypeScript.Node;
  readonly name: string;
  readonly nameNode: TypeScript.Node;
};

function functionOf(node: TypeScript.Node): Named | undefined {
  if (
    (ts.isFunctionDeclaration(node) || ts.isMethodDeclaration(node)) &&
    node.body !== undefined &&
    node.name !== undefined &&
    ts.isIdentifier(node.name)
  ) {
    return { fn: node, body: node.body, name: node.name.text, nameNode: node.name };
  }
  return ts.isVariableDeclaration(node) ? boundFunction(node) : undefined;
}

function boundFunction(node: TypeScript.VariableDeclaration): Named | undefined {
  const init = node.initializer;
  const callable =
    init !== undefined && (ts.isArrowFunction(init) || ts.isFunctionExpression(init));
  return callable && ts.isIdentifier(node.name)
    ? { fn: init, body: init.body, name: node.name.text, nameNode: node.name }
    : undefined;
}

function isGuarded(fn: TypeScript.Node, checker: Checker): boolean {
  return descendantsOf(fn).some(
    (node) =>
      ts.isIdentifier(node) &&
      (GUARD_NAME.test(node.text) ||
        GUARD_TYPES.has(checker.getTypeAtLocation(node).getSymbol()?.getName() ?? '')),
  );
}

function isSyntaxType(type: TypeScript.Type): boolean {
  const symbol = type.getSymbol() ?? type.aliasSymbol;
  const files = (symbol?.declarations ?? []).map((declaration) =>
    declaration.getSourceFile().fileName.replaceAll('\\', '/'),
  );
  const name = symbol?.getName() ?? '';
  return files.some((file) => SYNTAX_PACKAGES.test(file)) && name !== 'Type';
}

function isTypeApi(type: TypeScript.Type): boolean {
  const symbol = type.getSymbol();
  const declared = symbol?.declarations?.[0]?.getSourceFile().fileName.replaceAll('\\', '/') ?? '';
  return (
    /node_modules\/typescript\/lib\/typescript\.d\.ts$/u.test(declared) &&
    symbol?.getName() === 'Type'
  );
}

type Walk = {
  readonly fn: TypeScript.FunctionLikeDeclaration;
  readonly body: TypeScript.Node;
  readonly name: string;
  readonly symbol: TypeScript.Symbol;
};

function recursiveTarget(node: TypeScript.CallExpression): TypeScript.MemberName | undefined {
  const callee = node.expression;
  if (ts.isIdentifier(callee)) {
    return callee;
  }
  const onThis =
    ts.isPropertyAccessExpression(callee) && callee.expression.kind === ts.SyntaxKind.ThisKeyword;
  return onThis ? callee.name : undefined;
}

function recursiveCalls(
  { body, name, symbol }: Walk,
  checker: Checker,
): TypeScript.CallExpression[] {
  return descendantsOf(body)
    .filter((node) => node !== body)
    .filter(ts.isCallExpression)
    .filter((node) => {
      const target = recursiveTarget(node);
      return target?.text === name && checker.getSymbolAtLocation(target) === symbol;
    });
}

function findingOfWalk(walk: Walk, checker: Checker): Finding | undefined {
  for (const call of recursiveCalls(walk, checker)) {
    const via = findingOf(call, walk.fn, checker);
    if (via !== undefined) {
      return { call, name: walk.name, via };
    }
  }
  return undefined;
}

function walkOf(node: TypeScript.Node, checker: Checker): Walk | undefined {
  const found = functionOf(node);
  const symbol = found === undefined ? undefined : checker.getSymbolAtLocation(found.nameNode);
  return found !== undefined && symbol !== undefined
    ? { fn: found.fn, body: found.body, name: found.name, symbol }
    : undefined;
}

function findingsIn(sourceFile: TypeScript.SourceFile, checker: Checker): Finding[] {
  const findings: Finding[] = [];
  for (const node of descendantsOf(sourceFile)) {
    const walk = walkOf(node, checker);
    const finding = walk === undefined ? undefined : findingOfWalk(walk, checker);
    if (walk !== undefined && finding !== undefined && !isGuarded(walk.fn, checker)) {
      findings.push(finding);
    }
  }
  return findings;
}

function namedParameter(
  parameter: TypeScript.ParameterDeclaration | undefined,
  checker: Checker,
): { readonly name: TypeScript.Identifier; readonly symbol: TypeScript.Symbol } | undefined {
  if (parameter === undefined || !ts.isIdentifier(parameter.name)) {
    return undefined;
  }
  const symbol = checker.getSymbolAtLocation(parameter.name);
  return symbol === undefined ? undefined : { name: parameter.name, symbol };
}

function stepInto(
  argument: TypeScript.Expression,
  parameter: { readonly name: TypeScript.Identifier; readonly symbol: TypeScript.Symbol },
  checker: Checker,
): string | undefined {
  const paramType = checker.getTypeAtLocation(parameter.name);
  const argType = checker.getNonNullableType(checker.getTypeAtLocation(unwrap(argument)));
  const typed =
    (paramType.flags & ts.TypeFlags.Any) === 0 && (argType.flags & ts.TypeFlags.Any) === 0;
  const isType = isTypeApi(checker.getNonNullableType(paramType));
  const step =
    typed && !isSyntaxType(paramType)
      ? stepOf(argument, { checker, param: parameter.symbol, isType })
      : undefined;
  return step !== undefined && checker.isTypeAssignableTo(argType, paramType)
    ? step.via
    : undefined;
}

function findingOf(
  call: TypeScript.CallExpression,
  fn: TypeScript.FunctionLikeDeclaration,
  checker: Checker,
): string | undefined {
  for (const [index, argument] of call.arguments.entries()) {
    const parameter = namedParameter(fn.parameters[index], checker);
    const via = parameter === undefined ? undefined : stepInto(argument, parameter, checker);
    if (via !== undefined) {
      return via;
    }
  }
  return undefined;
}

const MESSAGE =
  '`{{name}}` recurses into `{{via}}` with no visited set or depth limit, so a cycle (a recursive type, a dependency graph, an error cause chain) overflows the stack. Pass a `Set` of visited values and return when the value is in it, or stop at a depth limit.';

export const rule = typedProgramRule({
  description:
    'Report a recursive walk over a graph that can contain cycles, with no visited set or depth limit',
  messageId: 'cyclic',
  messages: { cyclic: MESSAGE },
  findings: ({ sourceFile, checker }): ProgramFinding[] =>
    findingsIn(sourceFile, checker).map(({ call, name, via }) => ({
      node: call,
      data: { name, via },
    })),
});
