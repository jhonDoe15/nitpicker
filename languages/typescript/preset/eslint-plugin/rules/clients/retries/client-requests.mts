import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { resolveConstant } from '../../analysis/constant-resolution.mts';
import { memberName, unwrapped, type Context } from '../../security/security-values.mts';
import { leavesOut, retryingClient, type ClientKind } from './built-clients.mts';

export type ClientRequest = {
  readonly kind: ClientKind;
  readonly name: string;
};

const MODEL_REQUESTS = new Set(['create', 'parse', 'generate']);
const REQUEST_RETRIES = new Set(['maxRetries']);
const COMMAND = /^\w+Command$/u;
const PLAIN_COMMANDS = new Set([
  'ConverseCommand',
  'InvokeModelCommand',
  'PublishCommand',
  'SendEmailCommand',
  'SendMessageCommand',
]);

function commandName(context: Context, node: TSESTree.Node | undefined): string | undefined {
  const built = resolveConstant(context, node);
  return built?.type === AST_NODE_TYPES.NewExpression &&
    built.callee.type === AST_NODE_TYPES.Identifier &&
    COMMAND.test(built.callee.name)
    ? built.callee.name
    : undefined;
}

function namespaceRoot(member: TSESTree.MemberExpression): TSESTree.Node {
  const start = unwrapped(member.object);
  const chain = chainOf<TSESTree.Node>(start, (link) => {
    const object =
      link.type === AST_NODE_TYPES.MemberExpression ? unwrapped(link.object) : undefined;
    return object?.type === AST_NODE_TYPES.ThisExpression ? undefined : object;
  });
  return lastOf(chain, start);
}

function hasSpread(call: TSESTree.CallExpression): boolean {
  return call.arguments.some(({ type }) => type === AST_NODE_TYPES.SpreadElement);
}

function modelRequest(
  context: Context,
  callee: TSESTree.MemberExpression,
  name: string,
): ClientRequest | undefined {
  const kind = retryingClient(context, namespaceRoot(callee));
  return kind === 'model' ? { kind, name } : undefined;
}

export function clientRequest(
  context: Context,
  call: TSESTree.CallExpression,
): ClientRequest | undefined {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || hasSpread(call)) {
    return undefined;
  }
  const method = String(memberName(callee));
  if (MODEL_REQUESTS.has(method) && leavesOut(call.arguments[1], REQUEST_RETRIES)) {
    return modelRequest(context, callee, method);
  }
  const command = method === 'send' ? commandName(context, call.arguments[0]) : undefined;
  return command !== undefined && retryingClient(context, callee.object) === 'aws'
    ? { kind: 'aws', name: command }
    : undefined;
}

export function failsOnlyInService({ kind, name }: ClientRequest): boolean {
  return kind === 'model' ? name !== 'parse' : PLAIN_COMMANDS.has(name);
}
