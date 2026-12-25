import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../lifecycles/scope/close-scopes.mts';
import { awaited } from './support/awaited.mts';
import { isLog } from './logs.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { variableOf } from './support/scope.mts';
import type { FunctionNode } from '../../typed/syntax-views.mts';
import { contains } from '../../analysis/ancestry/ancestry.mts';
import { localFunction } from './support/local-functions.mts';
import { lastName, memberName, subtree, unwrap } from './support/names.mts';

const NOT_RECOVERY = new RegExp(
  [
    '^(?:cleanup|cleanUp|close|dispose|release|clear|stop|teardown|tearDown)(?:$|[A-Z_0-9])',
    '|^(?:empty|emptyList|emptyMap|emptySet|of|ofNullable|valueOf|singleton|singletonList',
    '|singletonMap|asList|copyOf|none|absent|format|toString|equals|hashCode|name|ordinal',
    '|size|length|success|ok|just|completedFuture|noContent|fail|map|filter|slice|join',
    '|split|trim|concat|from|stringify|keys|values|entries|freeze|assign|String|Number',
    '|Boolean|Array|Object)$|^(?:is|has|to|empty|format)[A-Z]|[Dd]efault',
    '|^(?:assert|print|log|warn|info|debug|trace|error|report|record|ignore|swallow|track',
    '|count|increment|metric|audit|alert|notify|emit|dispatch)',
  ].join(''),
  'u',
);
const GETTER = /^get[A-Z]/u;
const THROWS = /^(?:assertNever|unreachable|(?:re)?[tT]hrow(?:[A-Z]\w*)?)$/u;
const ENDS: ReadonlySet<string> = new Set(['abort', 'destroy', 'terminate']);
const SETTER = /^set[A-Z]/u;
const TIMER = /^set(?:Timeout|Immediate|Interval)$/u;
const FAILURES = /fail|reject|error|invalid|skip|problem/iu;
const FAILURE_WORD = /^(?:failed|failure|error|errored|rejected)$/iu;
const LISTENER = /^(?:on|handle)(?:[A-Z]\w*)?(?:Error|Failure|Failed)$/u;
const PLAIN_RECEIVERS: ReadonlySet<string> = new Set([
  'JSON',
  'Object',
  'Array',
  'Math',
  'String',
  'Number',
]);
const ADDING: ReadonlySet<string> = new Set(['push', 'add', 'set']);
const VERDICTS: ReadonlySet<string> = new Set(['ok', 'success', 'valid']);
const COLLECTIONS: ReadonlySet<string> = new Set(['Map', 'Set', 'WeakMap', 'WeakSet', 'Array']);

function receiverName(call: TSESTree.CallExpression): string | undefined {
  const callee = unwrap(call.callee);
  return callee.type === AST_NODE_TYPES.MemberExpression ? lastName(callee.object) : undefined;
}

function promisedCall(call: TSESTree.CallExpression): TSESTree.CallExpression | undefined {
  const [first] = call.arguments;
  if (receiverName(call) !== 'Promise' || first === undefined) {
    return undefined;
  }
  const value = unwrap(first);
  return value.type === AST_NODE_TYPES.CallExpression ? value : undefined;
}

function calledName(call: TSESTree.CallExpression): string | undefined {
  const callee = unwrap(call.callee);
  const direct = callee.type === AST_NODE_TYPES.Identifier || memberName(callee) !== undefined;
  const receiver = receiverName(call) ?? '';
  const plain = receiver === 'Promise' || PLAIN_RECEIVERS.has(receiver);
  return direct && !plain ? lastName(call.callee) : undefined;
}

function recoversByName(sourceCode: SourceCode, outer: TSESTree.CallExpression): boolean {
  const call = chainEnd(outer, promisedCall);
  const name = calledName(call);
  if (name === undefined) {
    return false;
  }
  const setter = SETTER.test(name) && !TIMER.test(name);
  return !(NOT_RECOVERY.test(name) || setter || isLog(sourceCode, call));
}

function isCall(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.CallExpression || node.type === AST_NODE_TYPES.NewExpression;
}

function ownCall(call: TSESTree.CallExpression): boolean {
  const callee = unwrap(call.callee);
  return (
    callee.type === AST_NODE_TYPES.Identifier ||
    (callee.type === AST_NODE_TYPES.MemberExpression &&
      callee.object.type === AST_NODE_TYPES.ThisExpression)
  );
}

function isGetter(call: TSESTree.CallExpression): boolean {
  return GETTER.test(lastName(call.callee) ?? '');
}

function onlyReads(found: FunctionNode): boolean {
  const { body } = found;
  if (body.type !== AST_NODE_TYPES.BlockStatement) {
    return subtree(body).every((node) => !isCall(node));
  }
  const [first, ...rest] = body.body;
  return (
    first?.type === AST_NODE_TYPES.ReturnStatement &&
    rest.length === 0 &&
    subtree(first).every((node) => !isCall(node))
  );
}

function asksSource(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  waited: boolean,
): boolean {
  if (!isGetter(call)) {
    return true;
  }
  const local = localFunction(sourceCode, call);
  return local === undefined
    ? waited || ownCall(call) || call.arguments.length > 0
    : !onlyReads(local);
}

export function recovers(
  sourceCode: SourceCode,
  statement: TSESTree.ReturnStatement | TSESTree.ExpressionStatement,
): boolean {
  const returned = statement.type === AST_NODE_TYPES.ReturnStatement;
  const value = returned ? statement.argument : statement.expression;
  const call = value === null ? undefined : awaited(value);
  if (value === null || call?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const waited = unwrap(value).type === AST_NODE_TYPES.AwaitExpression;
  const discarded = !returned && !waited && isGetter(call);
  return (
    !discarded &&
    (returned || ownCall(call)) &&
    recoversByName(sourceCode, call) &&
    asksSource(sourceCode, call, waited)
  );
}

export function endsOrThrows(call: TSESTree.CallExpression): boolean {
  const name = lastName(call.callee) ?? '';
  const callee = unwrap(call.callee);
  const another =
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type !== AST_NODE_TYPES.ThisExpression;
  const ends = ENDS.has(name) || (name === 'close' && call.arguments.length > 0);
  return THROWS.test(name) || (another && ends);
}

export function returnsSecondSource(
  sourceCode: SourceCode,
  statement: TSESTree.ReturnStatement,
  handler: TSESTree.Node,
): boolean {
  const returned = statement.argument === null ? undefined : unwrap(statement.argument);
  const variable = returned === undefined ? undefined : variableOf(sourceCode, returned);
  return (variable?.defs ?? []).some((def) => {
    if (def.node.type !== AST_NODE_TYPES.VariableDeclarator || !contains(handler, def.name)) {
      return false;
    }
    const init = def.node.init === null ? undefined : unwrap(def.node.init);
    const call = init?.type === AST_NODE_TYPES.AwaitExpression ? awaited(init) : undefined;
    return (
      call?.type === AST_NODE_TYPES.CallExpression &&
      recoversByName(sourceCode, call) &&
      asksSource(sourceCode, call, true)
    );
  });
}

function isNegated(node: TSESTree.Node): boolean {
  return node.parent?.type === AST_NODE_TYPES.UnaryExpression && node.parent.operator === '!';
}

function isNamed(node: TSESTree.Node, name: string): boolean {
  return node.type === AST_NODE_TYPES.Identifier && node.name === name;
}

function headerOf(attempt: TSESTree.TryStatement): TSESTree.Node | undefined {
  const round = attempt.parent.parent;
  return round?.type === AST_NODE_TYPES.WhileStatement ||
    round?.type === AST_NODE_TYPES.DoWhileStatement ||
    round?.type === AST_NODE_TYPES.ForStatement
    ? (round.test ?? undefined)
    : undefined;
}

export function retriesUntilFlagFlips(clause: TSESTree.CatchClause): boolean {
  const last = clause.parent.block.body.at(-1);
  const set = last?.type === AST_NODE_TYPES.ExpressionStatement ? last.expression : undefined;
  const header = headerOf(clause.parent);
  if (
    header === undefined ||
    set?.type !== AST_NODE_TYPES.AssignmentExpression ||
    set.operator !== '=' ||
    set.left.type !== AST_NODE_TYPES.Identifier ||
    set.right.type !== AST_NODE_TYPES.Literal ||
    typeof set.right.value !== 'boolean'
  ) {
    return false;
  }
  const { name } = set.left;
  const value = set.right.value;
  const waits = subtree(header).some((node) => isNamed(node, name) && isNegated(node) === value);
  const leaves = subtree(clause).some(
    (node) =>
      node.type === AST_NODE_TYPES.BreakStatement || node.type === AST_NODE_TYPES.ReturnStatement,
  );
  return waits && !leaves;
}

function keyName(property: TSESTree.ObjectLiteralElement): string {
  if (property.type !== AST_NODE_TYPES.Property) {
    return '';
  }
  return property.key.type === AST_NODE_TYPES.Identifier ? property.key.name : '';
}

function saysFailed(argument: TSESTree.Node): boolean {
  const value = unwrap(argument);
  return (
    value.type === AST_NODE_TYPES.ObjectExpression &&
    value.properties.some((property) => {
      const key = keyName(property);
      const denied =
        property.type === AST_NODE_TYPES.Property &&
        property.value.type === AST_NODE_TYPES.Literal &&
        property.value.value === false;
      return (VERDICTS.has(key) && denied) || key === 'reason' || key === 'error';
    })
  );
}

function isFailureWord(argument: TSESTree.Node): boolean {
  const value = unwrap(argument);
  return (
    value.type === AST_NODE_TYPES.Literal &&
    typeof value.value === 'string' &&
    FAILURE_WORD.test(value.value)
  );
}

export function keepsFailure(call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || !ADDING.has(memberName(callee) ?? '')) {
    return false;
  }
  return (
    FAILURES.test(lastName(callee.object) ?? '') ||
    call.arguments.some((argument) => saysFailed(argument) || isFailureWord(argument))
  );
}

export function tellsListener(call: TSESTree.CallExpression): boolean {
  return LISTENER.test(lastName(call.callee) ?? '');
}

export function isEmptyCollection(created: TSESTree.NewExpression): boolean {
  return COLLECTIONS.has(lastName(created.callee) ?? '') && created.arguments.length === 0;
}

function isEmptyLiteral(literal: TSESTree.Literal): boolean {
  return (
    !('regex' in literal) &&
    (literal.value === null ||
      literal.value === false ||
      literal.value === 0 ||
      literal.value === '')
  );
}

function isEmptyValue(node: TSESTree.Node): boolean {
  const value = unwrap(node);
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    return value.elements.length === 0;
  }
  if (value.type === AST_NODE_TYPES.ObjectExpression) {
    return value.properties.length === 0;
  }
  if (value.type === AST_NODE_TYPES.NewExpression) {
    return isEmptyCollection(value);
  }
  if (value.type === AST_NODE_TYPES.Identifier) {
    return value.name === 'undefined';
  }
  return value.type === AST_NODE_TYPES.Literal && isEmptyLiteral(value);
}

export function isEmptyObject(object: TSESTree.ObjectExpression): boolean {
  return object.properties.every(
    (property) =>
      property.type === AST_NODE_TYPES.Property &&
      !VERDICTS.has(keyName(property)) &&
      isEmptyValue(property.value),
  );
}
