import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../../../../../../../shared/traversal.mts';
import { chainOf, isIdentifierNamed, nameOf } from '../../../typed/node-views.mts';
import {
  bare,
  enclosingStatement,
  isResponse,
  namedMember,
  objectOf,
  shownText,
  type File,
} from '../file-view.mts';
import { namesError } from './errors.mts';

const STATUS = 'status';
const WRITE_HEAD = 'writeHead';
const SENDERS = new Set([
  'send',
  'json',
  'end',
  'redirect',
  'sendStatus',
  'sendFile',
  'jsonp',
  'render',
]);
const ALL_SENDERS = new Set([...SENDERS, 'download', 'sendfile']);
const CHAINED = new Set([
  STATUS,
  'code',
  'set',
  'header',
  'type',
  'contentType',
  'cookie',
  WRITE_HEAD,
  'setHeader',
  'append',
  'clearCookie',
]);
const WITH_STATUS = new Set([STATUS, 'code', WRITE_HEAD, 'sendStatus']);
const BEGINNINGS = new Set([WRITE_HEAD, 'write', 'flushHeaders']);
const SUCCESSES = new Set([
  'OK',
  'CREATED',
  'ACCEPTED',
  'NO_CONTENT',
  'RESET_CONTENT',
  'PARTIAL_CONTENT',
]);

const REFUSAL = 'refusal';

export type Weight = 'plain' | 'success' | 'refusal';

type Link = { readonly method: string; readonly receiver: TSESTree.Node };

export function callOf(expression: TSESTree.Node): TSESTree.CallExpression | undefined {
  const inner = chainEnd<TSESTree.Node>(bare(expression), (link) =>
    link.type === AST_NODE_TYPES.UnaryExpression && link.operator === 'void'
      ? bare(link.argument)
      : undefined,
  );
  return inner.type === AST_NODE_TYPES.CallExpression ? inner : undefined;
}

function linkOf(node: TSESTree.Node): Link | undefined {
  if (
    node.type !== AST_NODE_TYPES.CallExpression ||
    node.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return undefined;
  }
  const method = namedMember(node.callee);
  return method === undefined ? undefined : { method, receiver: bare(node.callee.object) };
}

function chainedObject(node: TSESTree.Node): TSESTree.Node | undefined {
  const link = linkOf(node);
  return link !== undefined && CHAINED.has(link.method) ? link.receiver : undefined;
}

function answeringRoot(
  file: File,
  call: TSESTree.Node,
  senders: ReadonlySet<string>,
): TSESTree.Node | undefined {
  const link = linkOf(call);
  if (link === undefined || !senders.has(link.method)) {
    return undefined;
  }
  const root = chainEnd(link.receiver, chainedObject);
  return isResponse(file, root) ? root : undefined;
}

export function sentBy(file: File, call: TSESTree.Node): TSESTree.Node | undefined {
  return answeringRoot(file, call, SENDERS);
}

export function sentOrLoadedBy(file: File, call: TSESTree.Node): TSESTree.Node | undefined {
  return answeringRoot(file, call, ALL_SENDERS);
}

export function onlyCloses(file: File, call: TSESTree.CallExpression): boolean {
  const link = linkOf(call);
  return link?.method === 'end' && call.arguments.length === 0 && isResponse(file, link.receiver);
}

export function settlesDeferred(call: TSESTree.Node): boolean {
  const link = linkOf(call);
  if (link?.method !== 'resolve' && link?.method !== 'reject') {
    return false;
  }
  return /defer(?:red)?$/iu.test(String(namedMember(link.receiver) ?? nameOf(link.receiver)));
}

export function breaksOff(file: File, call: TSESTree.Node): boolean {
  const link = linkOf(call);
  return link?.method === 'destroy' && isResponse(file, link.receiver);
}

export function prepares(file: File, expression: TSESTree.Node): boolean {
  const receiver = linkOf(callOf(expression) ?? expression)?.receiver;
  return receiver !== undefined && isResponse(file, chainEnd(receiver, chainedObject));
}

export function begins(file: File, expression: TSESTree.Node): boolean {
  const link = linkOf(callOf(expression) ?? expression);
  return link !== undefined && BEGINNINGS.has(link.method) && prepares(file, expression);
}

function statusWeight(file: File, status: TSESTree.Node): Weight {
  const shown = shownText(file, bare(status));
  if (status.type === AST_NODE_TYPES.Literal) {
    return shown.startsWith('2') ? 'success' : REFUSAL;
  }
  const dot = shown.lastIndexOf('.');
  if (dot === -1 || !shown.slice(0, dot).toLowerCase().includes(STATUS)) {
    return 'plain';
  }
  return SUCCESSES.has(shown.slice(dot + 1)) ? 'success' : REFUSAL;
}

function firstStatus(links: readonly TSESTree.Node[]): TSESTree.Node | undefined {
  return links
    .flatMap((node) => {
      const isStatus = WITH_STATUS.has(String(linkOf(node)?.method));
      return node.type === AST_NODE_TYPES.CallExpression && isStatus
        ? node.arguments.slice(0, 1)
        : [];
    })
    .at(0);
}

function sentStatus(call: TSESTree.Node): TSESTree.Node | undefined {
  const receiver = linkOf(call)?.receiver;
  return firstStatus([call, ...chainOf(receiver, chainedObject)]);
}

function setStatus(statement: TSESTree.Node, name: string): TSESTree.Node | undefined {
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    return undefined;
  }
  const { expression } = statement;
  if (expression.type === AST_NODE_TYPES.AssignmentExpression) {
    const { left, right } = expression;
    const isStatus = namedMember(left) === 'statusCode' && isIdentifierNamed(objectOf(left), name);
    return isStatus ? right : undefined;
  }
  const links = chainOf<TSESTree.Node>(callOf(expression), chainedObject);
  return isIdentifierNamed(links.at(-1), name) ? firstStatus(links) : undefined;
}

function earlierStatus(call: TSESTree.Node, name: string): TSESTree.Node | undefined {
  const statement = enclosingStatement(call);
  const block = statement?.parent;
  if (block?.type !== AST_NODE_TYPES.BlockStatement) {
    return undefined;
  }
  const place = block.body.findIndex((sibling) => sibling === statement);
  return block.body
    .slice(0, place)
    .flatMap((sibling) => setStatus(sibling, name) ?? [])
    .at(-1);
}

export function responseWeight(file: File, call: TSESTree.CallExpression, name: string): Weight {
  const [sent] = call.arguments;
  if (sent !== undefined && namesError(file, bare(sent))) {
    return REFUSAL;
  }
  const status = sentStatus(call) ?? earlierStatus(call, name);
  return status === undefined ? 'plain' : statusWeight(file, status);
}
