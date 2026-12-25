import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { contains, variableNamed } from '../analysis/ancestry/ancestry.mts';
import { calleeNameOf } from '../typed/syntax-views.mts';
import { ts } from '../typed/typescript-views.mts';

export type Chunk = {
  readonly variable: TSESLint.Scope.Variable;
  readonly receiver: TSESTree.Node;
  readonly scopeNode: TSESTree.Node;
  readonly outer?: TSESTree.Node;
};

export type Services = {
  readonly checker: TypeScript.TypeChecker;
  readonly toTs: (node: TSESTree.Node) => TypeScript.Node;
};

const { DefinitionType } = TSESLint.Scope;
const LISTENERS = new Set(['on', 'once', 'addListener', 'prependListener']);
const BINARY_TYPES = new Set(['Buffer', 'Uint8Array', 'ArrayBuffer', 'Uint8ClampedArray']);
const STREAM_TYPE =
  /Readable|Duplex|Transform|PassThrough|Socket|IncomingMessage|ReadStream|ChildProcess/u;
const STREAM_NAME = /^(?:stdout|stderr|stdin|socket|req|res|request|response|stream)$/u;
const ENCODED = /\bencoding\b|setEncoding/u;
const STRING_ENCODING = new RegExp(
  'createReadStream\\([^;]{0,200}?,\\s*[\'"`](?:utf-?8|utf16le|ucs-?2|latin1|binary|ascii|base64|hex)[\'"`]',
  'u',
);

function firstParameter(
  sourceCode: Readonly<TSESLint.SourceCode>,
  handler: TSESTree.Node,
): TSESLint.Scope.Variable | undefined {
  return sourceCode
    .getDeclaredVariables(handler)
    .find((variable) => variable.defs[0]?.type === DefinitionType.Parameter);
}

function listenerReceiver(callee: TSESTree.Node): TSESTree.Expression | undefined {
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    LISTENERS.has(callee.property.name)
    ? callee.object
    : undefined;
}

function dataHandler(
  node: TSESTree.CallExpression,
): TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression | undefined {
  const [event, handler] = node.arguments;
  const isData = event?.type === AST_NODE_TYPES.Literal && event.value === 'data';
  return isData &&
    (handler?.type === AST_NODE_TYPES.ArrowFunctionExpression ||
      handler?.type === AST_NODE_TYPES.FunctionExpression)
    ? handler
    : undefined;
}

export function dataListener(
  sourceCode: Readonly<TSESLint.SourceCode>,
  node: TSESTree.CallExpression,
): Chunk | undefined {
  const receiver = listenerReceiver(node.callee);
  const handler = dataHandler(node);
  if (receiver === undefined || handler === undefined) {
    return undefined;
  }
  const variable = firstParameter(sourceCode, handler);
  return variable === undefined ? undefined : { variable, receiver, scopeNode: handler };
}

function outerChunk(
  sourceCode: Readonly<TSESLint.SourceCode>,
  { left, right: receiver, body: scopeNode }: TSESTree.ForOfStatement,
): Chunk | undefined {
  const variable =
    left.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, left) : undefined;
  const inside = (variable?.references ?? []).filter(({ identifier }) =>
    contains(scopeNode, identifier),
  );
  const outer = inside[0]?.identifier;
  return variable === undefined ||
    outer === undefined ||
    inside.some((reference) => reference.isWrite())
    ? undefined
    : { variable, receiver, scopeNode, outer };
}

export function streamLoop(
  sourceCode: Readonly<TSESLint.SourceCode>,
  node: TSESTree.ForOfStatement,
): Chunk | undefined {
  const { left, right: receiver, body: scopeNode } = node;
  if (!node.await) {
    return undefined;
  }
  if (left.type !== AST_NODE_TYPES.VariableDeclaration) {
    return outerChunk(sourceCode, node);
  }
  const [variable] = sourceCode.getDeclaredVariables(left);
  return variable === undefined ? undefined : { variable, receiver, scopeNode };
}

export function typeNames(services: Services, node: TSESTree.Node): string[] {
  const type = services.checker.getTypeAtLocation(services.toTs(node));
  const parts = type.isUnion() ? type.types : [type];
  return parts.map((part) => part.getSymbol()?.getName() ?? part.aliasSymbol?.getName() ?? '');
}

export function isAny(services: Services, node: TSESTree.Node): boolean {
  const flags = services.checker.getTypeAtLocation(services.toTs(node)).flags;
  return (flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown)) !== 0;
}

export function isBinaryChunk(services: Services, node: TSESTree.Node): boolean {
  return typeNames(services, node).some((name) => BINARY_TYPES.has(name));
}

export function isStreamReceiver(services: Services, { receiver, outer }: Chunk): boolean {
  const named = outer === undefined || isAny(services, receiver);
  const name = named ? calleeNameOf(receiver) : undefined;
  return (
    (name !== undefined && STREAM_NAME.test(name)) ||
    typeNames(services, receiver).some((type) => STREAM_TYPE.test(type))
  );
}

export function hasEncodingEvidence(text: string): boolean {
  return ENCODED.test(text) || STRING_ENCODING.test(text);
}

export function yieldsStrings(
  sourceCode: Readonly<TSESLint.SourceCode>,
  receiver: TSESTree.Node,
): boolean {
  const [definition] =
    receiver.type === AST_NODE_TYPES.Identifier
      ? (variableNamed(sourceCode, receiver)?.defs ?? [])
      : [];
  const origin =
    definition?.node.type === AST_NODE_TYPES.VariableDeclarator ? definition.node.init : receiver;
  return (
    origin?.type === AST_NODE_TYPES.CallExpression &&
    sourceCode.getText(origin.callee) === 'Readable.from'
  );
}
