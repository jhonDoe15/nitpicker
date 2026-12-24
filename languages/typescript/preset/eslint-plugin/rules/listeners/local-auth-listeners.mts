import path from 'node:path';
import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { enclosingFunction, isFunctionNode } from '../caches/scope-names.mts';
import type { SourceCode } from '../typed/node-views.mts';
import { nextOfVariable } from './server-origins.mts';

const LOCAL_HELPER = new RegExp(
  'oauth|redirect|authori[sz]|loopback|login|auth_?code|openbrowser|callbackserver|' +
    'callbackport|callbackurl|authcallback',
  'iu',
);
const SSO = /(?:^|[^A-Za-z])sso(?![a-z])|Sso(?![a-z])|(?<![A-Z])SSO(?![A-Z])/u;
const OPTIONS_NAME = /opt|config|setting|arg|param|address|bind/iu;

type Creation = TSESTree.CallExpression | TSESTree.NewExpression;

export type Listen = {
  readonly sourceCode: SourceCode;
  readonly call: TSESTree.CallExpression;
  readonly receiver: TSESTree.Node;
  readonly filename: string;
};

function identifierNames(
  node: TSESTree.Node | TSESTree.FunctionExpression['id'] | false | undefined,
): string[] {
  return node !== false && node?.type === AST_NODE_TYPES.Identifier ? [node.name] : [];
}

function ownerNames(owner: TSESTree.Node): string[] {
  const parent = owner.parent;
  const own = identifierNames('id' in owner && owner.id);
  const declared =
    parent?.type === AST_NODE_TYPES.VariableDeclarator ? identifierNames(parent.id) : [];
  const method =
    parent?.type === AST_NODE_TYPES.MethodDefinition ? identifierNames(parent.key) : [];
  return [...own, ...declared, ...method];
}

function creationOf(sourceCode: SourceCode, receiver: TSESTree.Node): Creation | undefined {
  const value =
    receiver.type === AST_NODE_TYPES.Identifier ? nextOfVariable(sourceCode, receiver) : receiver;
  return typeof value !== 'boolean' &&
    (value.type === AST_NODE_TYPES.CallExpression || value.type === AST_NODE_TYPES.NewExpression)
    ? value
    : undefined;
}

function ownTexts({ sourceCode, call, receiver }: Listen): string[] {
  const handlers = (creationOf(sourceCode, receiver)?.arguments ?? []).filter(
    (argument) => isFunctionNode(argument) || argument.type === AST_NODE_TYPES.Identifier,
  );
  return [...handlers, ...call.arguments.filter(isFunctionNode)].map((node) =>
    sourceCode.getText(node),
  );
}

export function mentionsLocalHelper(listen: Listen): boolean {
  const owner = enclosingFunction(listen.call);
  const texts = [
    ...(listen.receiver.type === AST_NODE_TYPES.Identifier ? [listen.receiver.name] : []),
    path.basename(listen.filename),
    ...(owner === undefined ? [] : ownerNames(owner)),
    ...ownTexts(listen),
  ];
  return texts.some((text) => LOCAL_HELPER.test(text) || SSO.test(text));
}

function closesInCallback(call: TSESTree.CallExpression, sourceCode: SourceCode): boolean {
  return call.arguments.some(
    (argument) => isFunctionNode(argument) && sourceCode.getText(argument).includes('.close('),
  );
}

export function isProbeOrOptions(call: TSESTree.CallExpression, sourceCode: SourceCode): boolean {
  const [first] = call.arguments;
  if (first?.type === AST_NODE_TYPES.Literal && first.value === 0) {
    return true;
  }
  if (first?.type === AST_NODE_TYPES.Identifier && OPTIONS_NAME.test(first.name)) {
    return true;
  }
  return closesInCallback(call, sourceCode);
}
