import type TypeScript from 'typescript';
import type { ProgramScope } from '../../program-rules/typed-program-rule.mts';
import { enclosingFunction } from '../../record-scope/ownership-checks.mts';
import { calleeName } from '../../request-inputs/sources/request-calls.mts';
import { descendantsOf, ts } from '../../typed/typescript-views.mts';
import { declarationOf, isUndefined, ownerOf, rootOf, wrapped } from './value-paths.mts';

const CHOSEN = 'chosen';
const INPUT = 'input';
const LOCAL = 'local';

export type Origin = {
  readonly kind: typeof CHOSEN | typeof INPUT | typeof LOCAL;
  readonly identity: boolean;
};

const IDENTITY = /session|auth(?:$|[^o]|o[^r])|viewer|principal|user/iu;
export const ARRAY_FILTER = 'filter';
const SCOPING = /scope|filter/iu;
const READERS = new Set([
  'Boolean',
  'Number',
  'String',
  'cookies',
  'get',
  'getAll',
  'header',
  'headers',
  'json',
  'opts',
  'param',
  'parse',
  'parseAsync',
  'parseInt',
  'query',
  'safeParse',
  'safeParseAsync',
  'valid',
  'validate',
  'validateAsync',
  'validateSync',
]);
const MAX_DEPTH = 12;
const ARGUMENT_DEPTH = 4;

type Trace = {
  readonly scope: ProgramScope;
  readonly identity: boolean;
  readonly read: boolean;
  readonly replaced: boolean;
  readonly depth: number;
};

function isFallback(node: TypeScript.Node): node is TypeScript.BinaryExpression {
  return (
    ts.isBinaryExpression(node) &&
    (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken ||
      node.operatorToken.kind === ts.SyntaxKind.BarBarToken)
  );
}

function isInput(node: TypeScript.Expression, trace: Trace): boolean {
  const depth = trace.depth + ARGUMENT_DEPTH;
  return followed(node, { ...trace, depth, identity: false, read: false }).kind === INPUT;
}

function isReadFromInput(node: TypeScript.CallExpression, trace: Trace): boolean {
  const callee = node.expression;
  if (!ts.isPropertyAccessExpression(callee)) {
    return node.arguments.some((argument) => isInput(argument, trace));
  }
  const receiver = callee.expression;
  return (
    !ts.isAwaitExpression(node.parent) &&
    rootOf(receiver).kind !== ts.SyntaxKind.ThisKeyword &&
    isInput(receiver, trace)
  );
}

function callOrigin(node: TypeScript.CallExpression, trace: Trace): Origin {
  const { identity } = trace;
  const name = calleeName(node) ?? '';
  if (SCOPING.test(name) && name !== ARRAY_FILTER && !trace.replaced) {
    return { kind: CHOSEN, identity: false };
  }
  if (READERS.has(name)) {
    return { kind: INPUT, identity };
  }
  if (IDENTITY.test(name)) {
    return { kind: LOCAL, identity: true };
  }
  return { kind: isReadFromInput(node, trace) ? INPUT : LOCAL, identity };
}

function variableOrigin(
  variable: TypeScript.VariableDeclaration,
  trace: Trace,
  picked: boolean,
): Origin {
  const { identity } = trace;
  if (isClearedLater(variable)) {
    return { kind: CHOSEN, identity };
  }
  const loop = variable.parent.parent;
  const source = ts.isForOfStatement(loop) ? loop.expression : variable.initializer;
  if (source === undefined) {
    return { kind: variable.getSourceFile().isDeclarationFile ? LOCAL : CHOSEN, identity };
  }
  return followed(source, { ...trace, read: trace.read || picked });
}

function nameOrigin(name: TypeScript.Identifier, trace: Trace): Origin {
  const identity = trace.identity || (trace.read && IDENTITY.test(name.text));
  const declaration = declarationOf(name, trace.scope);
  const owner = declaration === undefined ? undefined : ownerOf(declaration);
  if (owner !== undefined && ts.isVariableDeclaration(owner)) {
    return variableOrigin(owner, { ...trace, identity }, owner !== declaration);
  }
  return { kind: owner !== undefined && ts.isParameter(owner) ? INPUT : LOCAL, identity };
}

function accessOrigin(
  node: TypeScript.PropertyAccessExpression | TypeScript.ElementAccessExpression,
  trace: Trace,
): Origin {
  const named = ts.isPropertyAccessExpression(node) && IDENTITY.test(node.name.text);
  return followed(node.expression, {
    ...trace,
    identity: trace.identity || (trace.read && named),
    read: true,
  });
}

function isClearedLater(owner: TypeScript.VariableDeclaration): boolean {
  if ((ts.getCombinedNodeFlags(owner) & ts.NodeFlags.Const) !== 0 || !ts.isIdentifier(owner.name)) {
    return false;
  }
  const { text } = owner.name;
  return descendantsOf(enclosingFunction(owner) ?? owner.getSourceFile()).some(
    (node) =>
      ts.isBinaryExpression(node) &&
      node.operatorToken.kind === ts.SyntaxKind.EqualsToken &&
      ts.isIdentifier(node.left) &&
      node.left.text === text &&
      isUndefined(node.right),
  );
}

function branchOrigin(node: TypeScript.ConditionalExpression, trace: Trace): Origin {
  const { checker } = trace.scope;
  const branches = [node.whenTrue, node.whenFalse];
  const origins = branches
    .filter((branch) => includesUndefined(checker.getTypeAtLocation(branch)))
    .map((branch) => followed(branch, trace));
  if (branches.some(isUndefined) || origins.some(({ kind }) => kind === CHOSEN)) {
    return { kind: CHOSEN, identity: trace.identity };
  }
  const local = { kind: LOCAL, identity: origins.some(({ identity }) => identity) } as const;
  return origins.find(({ kind }) => kind === INPUT) ?? local;
}

function passedOn(node: TypeScript.Expression): TypeScript.Expression | undefined {
  if (ts.isAwaitExpression(node)) {
    return node.expression;
  }
  return isFallback(node) ? node.left : wrapped(node);
}

function isChoice(node: TypeScript.Expression): boolean {
  return (
    ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken
  );
}

function readOrigin(node: TypeScript.Expression, trace: Trace): Origin {
  if (ts.isConditionalExpression(node)) {
    return branchOrigin(node, trace);
  }
  if (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node)) {
    return accessOrigin(node, trace);
  }
  if (ts.isCallExpression(node)) {
    return callOrigin(node, trace);
  }
  if (ts.isIdentifier(node)) {
    return nameOrigin(node, trace);
  }
  const kind = node.kind === ts.SyntaxKind.ThisKeyword ? INPUT : LOCAL;
  return { kind, identity: trace.identity };
}

function followed(node: TypeScript.Expression, trace: Trace): Origin {
  if (trace.depth > MAX_DEPTH || isUndefined(node) || isChoice(node)) {
    return { kind: CHOSEN, identity: trace.identity };
  }
  const replaced = trace.replaced || (isFallback(node) && isUndefined(node.right));
  const next = { ...trace, replaced, depth: trace.depth + 1 };
  const inner = passedOn(node);
  return inner === undefined ? readOrigin(node, next) : followed(inner, next);
}

export function includesUndefined(type: TypeScript.Type): boolean {
  return type.isUnion() && type.types.some((part) => (part.flags & ts.TypeFlags.Undefined) !== 0);
}

export function originOf(value: TypeScript.Expression, scope: ProgramScope): Origin {
  return followed(value, { scope, identity: false, read: false, replaced: false, depth: 0 });
}
