import { isOneOf, present } from '../../../near-duplicates/tree/nodes.mts';
import { textOf } from '../../../values/readers.mts';
import type { ModelName } from '../../../logic/typed/term-types.mts';
import type { FlowNode, ModelScope } from '../typed/decided-types.mts';

export const INDEX = 'index';

const PYTHON_BUILTINS: Readonly<Record<string, ModelName>> = { len: 'size', abs: 'absolute' };
const GO_BUILTINS: Readonly<Record<string, ModelName>> = { len: 'size', cap: 'size' };
const GO_TEXT_SEARCHES = new Set([
  'Index',
  'LastIndex',
  'IndexByte',
  'LastIndexByte',
  'IndexRune',
  'IndexFunc',
  'LastIndexFunc',
  'IndexAny',
  'LastIndexAny',
]);
const GO_SEARCHES = new Map([
  ['strings', GO_TEXT_SEARCHES],
  ['bytes', GO_TEXT_SEARCHES],
  ['slices', new Set(['Index', 'IndexFunc'])],
]);
const PYTHON_SEARCHES = new Set(['find', 'rfind']);
const PYTHON_STRINGS = new Set(['str']);

export function typeOfName(node: FlowNode, scope: ModelScope): string | undefined {
  return node.value === undefined ? undefined : scope.types.get(node.value);
}

function isGoSearch(callee: FlowNode): boolean {
  const owner = callee.kind === 'member' ? callee.children[0] : undefined;
  if (owner?.kind !== 'name' || owner.binding !== 'free') {
    return false;
  }
  const searches = GO_SEARCHES.get(textOf(owner.value));
  return searches !== undefined && isOneOf(searches, callee.value);
}

function isPythonSearch(callee: FlowNode, scope: ModelScope): boolean {
  const receiver = callee.kind === 'member' ? callee.children[0] : undefined;
  const type = receiver?.kind === 'name' ? typeOfName(receiver, scope) : undefined;
  return isOneOf(PYTHON_SEARCHES, callee.value) && isOneOf(PYTHON_STRINGS, type);
}

function isSearch(callee: FlowNode, scope: ModelScope): boolean {
  return (scope.go && isGoSearch(callee)) || (scope.python && isPythonSearch(callee, scope));
}

function namedBuiltin(
  call: FlowNode,
  builtins: Readonly<Record<string, ModelName>>,
): ModelName | undefined {
  const [rawCallee, ...args] = call.children;
  const callee = present(rawCallee);
  const isBuiltin = callee.kind === 'name' && callee.binding === 'free' && args.length === 1;
  const builtin = isBuiltin ? (callee.text ?? callee.value) : undefined;
  return builtin !== undefined && Object.hasOwn(builtins, builtin) ? builtins[builtin] : undefined;
}

export function builtinModel(call: FlowNode, scope: ModelScope): ModelName | undefined {
  if (isSearch(present(call.children[0]), scope)) {
    return INDEX;
  }
  return namedBuiltin(call, scope.python ? PYTHON_BUILTINS : GO_BUILTINS);
}
