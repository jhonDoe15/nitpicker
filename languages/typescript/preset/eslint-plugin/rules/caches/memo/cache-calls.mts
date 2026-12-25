import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../typed/node-views.mts';
import type { Variable } from '../scope-names.mts';

export type MethodCall = TSESTree.CallExpression & { readonly callee: TSESTree.MemberExpression };
export type StoreCall = {
  readonly setter: MethodCall;
  readonly keys: readonly TSESTree.Node[];
  readonly value: TSESTree.Node;
  readonly readers: readonly MethodCall[];
};

const READERS = new Set(['get', 'has']);
const SETTERS = new Set(['set']);

function isMethodCall(
  call: TSESTree.CallExpression,
  methods: ReadonlySet<string>,
): call is MethodCall {
  const { callee } = call;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    methods.has(callee.property.name)
  );
}

function callsWith(
  variable: Variable,
  methods: ReadonlySet<string>,
  position: number,
): MethodCall[] {
  return variable.references.flatMap((reference) => {
    const argument = reference.identifier;
    const call = argument.parent;
    const isKey =
      call.type === AST_NODE_TYPES.CallExpression && call.arguments[position] === argument;
    return isKey && isMethodCall(call, methods) ? [call] : [];
  });
}

export function receiverText(sourceCode: SourceCode, call: MethodCall): string {
  return sourceCode.getText(call.callee.object);
}

function keyPairText(sourceCode: SourceCode, call: MethodCall): string | undefined {
  const [first, second] = call.arguments;
  return first === undefined || second === undefined
    ? undefined
    : JSON.stringify([sourceCode.getText(first), sourceCode.getText(second)]);
}

function storeOf(
  sourceCode: SourceCode,
  setter: MethodCall,
  { known, position }: { readonly known: readonly MethodCall[]; readonly position: number },
): StoreCall | undefined {
  const receiver = receiverText(sourceCode, setter);
  const readers = known.filter((read) => receiverText(sourceCode, read) === receiver);
  const [first, second, third] = setter.arguments;
  const pair = keyPairText(sourceCode, setter);
  const paired = readers.filter((read) => keyPairText(sourceCode, read) === pair);
  if (first === undefined || second === undefined) {
    return undefined;
  }
  if (third !== undefined && paired.length > 0) {
    return { setter, keys: [first, second], value: third, readers: paired };
  }
  return position === 0 && readers.length > 0
    ? { setter, keys: [first], value: second, readers }
    : undefined;
}

export function storesUnder(sourceCode: SourceCode, key: Variable): StoreCall[] {
  return [0, 1].flatMap((position) => {
    const known = callsWith(key, READERS, position);
    return callsWith(key, SETTERS, position).flatMap((setter) => {
      const store = storeOf(sourceCode, setter, { known, position });
      return store === undefined ? [] : [store];
    });
  });
}
