import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  behaviourForDependencyOf,
  behaviourForSource,
} from '../../../dependency-versions/source/source-behaviour.mts';
import { calleeLabel, constructedName, type ModuleScope } from '../database/orm/orm-modules.mts';
import { resolvedValue } from '../security/security-values.mts';
import {
  either,
  keyState,
  LOGS_ONLY,
  MISSING,
  nestedState,
  optionsOf,
  SET,
  UNKNOWN,
  type State,
} from './timeout-options.mts';

type WarnsOnly = () => boolean;

const NODE_HANDLER = 'NodeHttpHandler';
const HANDLER_PACKAGE = '@smithy/node-http-handler';
const HANDLERS = new Set([NODE_HANDLER, 'NodeHttp2Handler', 'FetchHttpHandler']);
const HTTP2_CLIENTS = new Set(
  [
    'bedrock-agent-runtime',
    'bedrock-runtime',
    'connecthealth',
    'healthlake',
    'kinesis',
    'lex-runtime-v2',
    'polly',
    'qbusiness',
    'sagemaker-runtime-http2',
    'transcribe-streaming',
  ].map((service) => `@aws-sdk/client-${service}`),
);
const ONLY_WARNS = 'smithy/request-timeout-only-warns';

function isHandlerName(name: string | undefined): boolean {
  return name !== undefined && HANDLERS.has(name);
}

function isHandlerNew(value: TSESTree.Node): value is TSESTree.NewExpression {
  return value.type === AST_NODE_TYPES.NewExpression && isHandlerName(constructedName(value));
}

function isHandlerFactory(value: TSESTree.Node): value is TSESTree.CallExpression {
  return (
    value.type === AST_NODE_TYPES.CallExpression &&
    isHandlerName(calleeLabel(value)?.split('.')[0]) &&
    constructedName(value) === 'create'
  );
}

function requestTimeoutState(
  { context }: ModuleScope,
  node: TSESTree.Node | undefined,
  warnsOnly: WarnsOnly,
): State {
  const options = optionsOf(context, node);
  if (options === undefined) {
    return UNKNOWN;
  }
  const request = keyState(options, 'requestTimeout');
  const socket = keyState(options, 'socketTimeout');
  const isUnlimited =
    request === SET &&
    socket === MISSING &&
    keyState(options, 'throwOnRequestTimeout') === MISSING &&
    warnsOnly();
  return isUnlimited ? LOGS_ONLY : either([request, socket]);
}

function isImportedNodeHandler(scope: ModuleScope, label: string | undefined): boolean {
  const [owner, member] = String(label).split('.');
  const binding = scope.bindings.get(String(owner));
  const name = binding?.imported === '*' ? member : binding?.imported;
  return binding?.source === HANDLER_PACKAGE && name === NODE_HANDLER;
}

function handlerState(scope: ModuleScope, node: TSESTree.Node, client: string): State {
  const { context } = scope;
  const value = resolvedValue(context, node);
  if (value?.type === AST_NODE_TYPES.ObjectExpression) {
    return requestTimeoutState(
      scope,
      value,
      () =>
        !HTTP2_CLIENTS.has(client) &&
        behaviourForDependencyOf(client, ONLY_WARNS, context.filename) === 'holds',
    );
  }
  if (value === undefined || !(isHandlerNew(value) || isHandlerFactory(value))) {
    return UNKNOWN;
  }
  return value.arguments.length === 0
    ? MISSING
    : requestTimeoutState(
        scope,
        value.arguments[0],
        () =>
          isImportedNodeHandler(scope, calleeLabel(value)) &&
          behaviourForSource(ONLY_WARNS, context.filename) === 'holds',
      );
}

export function awsState(
  scope: ModuleScope,
  config: TSESTree.Node | undefined,
  client: string,
): State {
  if (config === undefined) {
    return MISSING;
  }
  const options = optionsOf(scope.context, config);
  return options === undefined
    ? UNKNOWN
    : nestedState(options, 'requestHandler', (_, node) => handlerState(scope, node, client));
}
