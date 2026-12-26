import { isOneOf, present, rebuild } from '../../../near-duplicates/tree/nodes.mts';
import { isCollectionKind, kindOfType } from './types.mts';
import { textOf } from '../../../values/readers.mts';
import { builtinModel, INDEX, typeOfName } from './builtins.mts';
import type { ModelName } from '../../../logic/typed/term-types.mts';
import type { FlowNode, ModelScope } from '../typed/decided-types.mts';

const STRING = 'string';
const LENGTH = 'length';
const IS_EMPTY = 'isEmpty';
const ARRAY = 'array';

const INDEX_SEARCHES = new Set(['indexOf', 'lastIndexOf', 'indexOfFirst', 'indexOfLast']);
const MATH = new Set(['Math', 'StrictMath']);
const STRING_READS = new Set([
  LENGTH,
  IS_EMPTY,
  'isBlank',
  'trim',
  'strip',
  'toLowerCase',
  'toUpperCase',
  'hashCode',
]);
const OPTIONAL_READS = new Set(['isPresent', IS_EMPTY]);
const COLLECTION_READS = new Set(['size', IS_EMPTY]);
const FLOAT_LITERAL = /[.eEdDfF]/u;

function withoutText(node: FlowNode): FlowNode {
  const { text: _text, ...rest } = node;
  return rest;
}

function withoutModel(node: FlowNode): FlowNode {
  const { model: _model, ...rest } = node;
  return rest;
}

function receiverKind(receiver: FlowNode | undefined, scope: ModelScope): string | undefined {
  const type =
    receiver?.kind === 'name' && receiver.value !== undefined
      ? scope.types.get(receiver.value)
      : undefined;
  return type === undefined ? undefined : kindOfType(type, scope.resolver);
}

function sizeName(kind: string | undefined): string {
  return kind === STRING ? 'length' : 'size';
}

function sizeOf(
  call: FlowNode,
  { receiver, kind }: { readonly receiver: FlowNode; readonly kind: string | undefined },
  scope: ModelScope,
): FlowNode {
  const name = sizeName(kind);
  const member = withoutText({ ...call, kind: 'member', value: name, children: [receiver] });
  return scope.kotlin
    ? { ...member, ...(call.text === undefined ? {} : { text: call.text }), model: 'size' }
    : { ...call, kind: 'call', children: [member], model: 'size' };
}

function isSearchable(kind: string | undefined): boolean {
  return kind === STRING || isCollectionKind(kind);
}

function isEmptiness(call: FlowNode, callee: FlowNode, scope: ModelScope): string | undefined {
  const kind = receiverKind(callee.children[0], scope);
  const isEmpty = callee.value === IS_EMPTY || callee.value === 'isNotEmpty';
  return isSearchable(kind) && isEmpty && call.children.length === 1 ? kind : undefined;
}

function emptiness(
  call: FlowNode,
  callee: FlowNode,
  [kind, scope]: readonly [string | undefined, ModelScope],
): FlowNode {
  const size = sizeOf(call, { receiver: present(callee.children[0]), kind }, scope);
  const zero: FlowNode = { kind: 'literal', literal: 'number', value: '0', children: [] };
  const operator = callee.value === IS_EMPTY ? '==' : '!=';
  return { ...call, kind: 'binary', value: operator, children: [size, zero] };
}

function isFloatArgument(argument: FlowNode, scope: ModelScope): boolean {
  if (argument.kind === 'literal') {
    return argument.literal === 'number' && FLOAT_LITERAL.test(String(argument.value));
  }
  return receiverKind(argument, scope) === 'float';
}

function isMathCall(callee: FlowNode): boolean {
  const owner = callee.kind === 'member' ? present(callee.children[0]) : undefined;
  return owner?.kind === 'name' && isOneOf(MATH, owner.value);
}

function isKotlinAbs(callee: FlowNode, scope: ModelScope): boolean {
  const text = textOf(callee.text);
  return scope.kotlin && (text === 'kotlin.math.abs' || (text === 'abs' && callee.kind === 'name'));
}

function isFloatAbsolute(callee: FlowNode, args: readonly FlowNode[], scope: ModelScope): boolean {
  if (callee.value !== 'abs' || args.length !== 1 || !isFloatArgument(present(args[0]), scope)) {
    return false;
  }
  return isMathCall(callee) || isKotlinAbs(callee, scope);
}

function modelOfCall(call: FlowNode, scope: ModelScope): ModelName | undefined {
  const [rawCallee, ...args] = call.children;
  const callee = present(rawCallee);
  if (isFloatAbsolute(callee, args, scope)) {
    return 'absolute';
  }
  const isRandom = callee.value === 'random' && args.length === 0 && isMathCall(callee);
  return isRandom ? 'random' : undefined;
}

function readsOf(kind: string | undefined): ReadonlySet<string> {
  if (kind === STRING) {
    return STRING_READS;
  }
  if (kind === 'optional') {
    return OPTIONAL_READS;
  }
  return isCollectionKind(kind) ? COLLECTION_READS : new Set();
}

function isSizeRead(name: string | undefined, kind: string): boolean {
  return (name === 'size' && isCollectionKind(kind)) || (name === LENGTH && kind === STRING);
}

function modelOfMember(call: FlowNode, scope: ModelScope): ModelName | undefined {
  const [rawCallee, ...args] = call.children;
  const callee = present(rawCallee);
  const kind = receiverKind(callee.children[0], scope);
  if (kind === undefined) {
    return undefined;
  }
  if (args.length === 0 && isSizeRead(callee.value, kind)) {
    return 'size';
  }
  if (isOneOf(INDEX_SEARCHES, callee.value) && isSearchable(kind)) {
    return INDEX;
  }
  return args.length === 0 && isOneOf(readsOf(kind), callee.value) ? 'stable' : undefined;
}

function getterKey(callee: FlowNode, scope: ModelScope): string | undefined {
  if (callee.kind === 'name') {
    return present(callee.value).replace(/\(\)$/u, '');
  }
  const owner = callee.kind === 'member' ? callee.children[0] : undefined;
  if (owner === undefined) {
    return undefined;
  }
  const type = owner.kind === 'this' ? scope.owner : typeOfName(owner, scope);
  return type === undefined ? undefined : `${type.replace(/<.*$/u, '')}#${String(callee.value)}`;
}

function modelOfGetter(call: FlowNode, scope: ModelScope): ModelName | undefined {
  const [callee, ...args] = call.children;
  const key = args.length === 0 ? getterKey(present(callee), scope) : undefined;
  return key !== undefined && scope.getters.has(key) ? 'stable' : undefined;
}

function withModel(call: FlowNode, model: ModelName | undefined): FlowNode {
  return model === undefined ? call : { ...call, model };
}

function annotatedJvmCall(call: FlowNode, scope: ModelScope): FlowNode {
  const callee = present(call.children[0]);
  const kind = callee.kind === 'member' ? isEmptiness(call, callee, scope) : undefined;
  if (kind !== undefined) {
    return emptiness(call, callee, [kind, scope]);
  }
  const model =
    modelOfCall(call, scope) ??
    (callee.kind === 'member' ? modelOfMember(call, scope) : undefined) ??
    modelOfGetter(call, scope);
  return withModel(call, model);
}

function annotatedCall(call: FlowNode, scope: ModelScope): FlowNode {
  return scope.python || scope.go
    ? withModel(call, builtinModel(call, scope))
    : annotatedJvmCall(call, scope);
}

function annotatedMember(member: FlowNode, scope: ModelScope): FlowNode {
  const kind = receiverKind(member.children[0], scope);
  const isSize = member.value === 'size' && (kind === ARRAY || isCollectionKind(kind));
  const isLength = member.value === LENGTH && (kind === ARRAY || kind === STRING);
  return isSize || isLength ? { ...member, model: 'size' } : member;
}

function annotatedKotlinCount(call: FlowNode, scope: ModelScope): FlowNode {
  const callee = present(call.children[0]);
  const kind = callee.kind === 'member' ? receiverKind(callee.children[0], scope) : undefined;
  const isCount = callee.value === 'count' && call.children.length === 1;
  if (!(scope.kotlin && isCount && (kind === ARRAY || isCollectionKind(kind)))) {
    return annotatedCall(call, scope);
  }
  return sizeOf(call, { receiver: present(callee.children[0]), kind }, scope);
}

function plain(callee: FlowNode): FlowNode {
  return callee.model === undefined ? callee : withoutModel(callee);
}

export function modelledTree(tree: FlowNode, scope: ModelScope): FlowNode {
  return rebuild(tree, (node: FlowNode, children: FlowNode[]): FlowNode => {
    const built = { ...node, children };
    if (node.kind === 'call') {
      const [callee, ...args] = children;
      return annotatedKotlinCount({ ...built, children: [plain(present(callee)), ...args] }, scope);
    }
    return node.kind === 'member' ? annotatedMember(built, scope) : built;
  });
}
