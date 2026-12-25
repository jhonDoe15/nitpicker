import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import type { CallLike } from '../../../typed/syntax-views.mts';
import { onlyCloses, sentOrLoadedBy } from '../answers/response.mts';
import {
  bare,
  definitionOf,
  isNullish,
  namedMember,
  objectOf,
  rootOf,
  shownText,
  type File,
} from '../file-view.mts';

const { DefinitionType } = TSESLint.Scope;
const LOGGERS = new Set<string | undefined>([
  'console',
  'logger',
  'log',
  'winston',
  'debug',
  'logging',
]);
const RECORDERS = new Set(['inc', 'dec', 'observe', 'log']);
const METRIC_OBJECTS = new Set(['metrics', 'statsd', 'telemetry']);
const CLEAN_UPS = new Set([
  'release',
  'close',
  'closeSync',
  'end',
  'off',
  'removeListener',
  'removeAllListeners',
  'removeEventListener',
  '$disconnect',
  'endSession',
]);
const CLEAN_UP =
  /^(?:cleanup|clean_up|teardown|dispose|release|releaselock|releaseconnection|releaseclient|unlock)$/iu;
const CLEANS = /^clean(?:$|[A-Z_])/u;
const CONNECTIONS = /(?:client|agent|server|pool|conn|connection|db|mongoose)$/u;
const LABELLED = new Set<string | undefined>(['node', 'self']);
const TIMER_ENDS = new Set<string | undefined>(['clearTimeout', 'clearInterval', 'clearImmediate']);
const DROPPED = /^(?:req|res|conn)$|(?:request|response|socket|stream|connection)$/u;
const REMOVERS = new Set<string | undefined>(['unlink', 'unlinkSync', 'rm', 'rmSync', 'remove']);
const UPLOAD = /^(?:req|request)[.[]files?(?:[.[]|$)/u;
const VALUE_ROOTS = new Set([
  'Math',
  'Number',
  'String',
  'Boolean',
  'Date',
  'Object',
  'Array',
  'performance',
]);
const VALUE_CALLS = new Set(['parseInt', 'parseFloat', 'JSON.stringify', 'encodeURIComponent']);
const VALUE_OBJECTS = new Set(['Date', 'Map', 'Set', 'Error', 'URL', 'URLSearchParams']);
const CHANGERS = new Set([
  'Object.assign',
  'Object.defineProperty',
  'Object.defineProperties',
  'Object.setPrototypeOf',
  'Object.freeze',
]);

function linkBelow(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return bare(node.callee);
  }
  const object = objectOf(node);
  return object === undefined ? undefined : bare(object);
}

function objectNames(callee: TSESTree.Node): string[] {
  const object = objectOf(callee);
  return chainOf<TSESTree.Node>(object && bare(object), linkBelow)
    .flatMap((node) => nameOf(node) ?? namedMember(node) ?? [])
    .map((name) => name.replace(/^_+/u, '').toLowerCase());
}

function isUpload(file: File, path: TSESTree.Node | undefined): boolean {
  if (path === undefined) {
    return false;
  }
  if (UPLOAD.test(shownText(file, path))) {
    return true;
  }
  const root = rootOf(path);
  const definition = definitionOf(file, root);
  if (definition?.type !== DefinitionType.Variable || definition.node.init === null) {
    return false;
  }
  const init = shownText(file, bare(definition.node.init));
  const isPicked = definition.node.id.type === AST_NODE_TYPES.ObjectPattern;
  return UPLOAD.test(init) || (isPicked && UPLOAD.test(`${init}.${shownText(file, root)}`));
}

function isCleanUp(name: string): boolean {
  return CLEAN_UP.test(name) || CLEANS.test(name);
}

function letsGo(
  call: TSESTree.CallExpression,
  method: string,
  [nearest = '']: readonly string[],
): boolean {
  if (method !== 'destroy' && method !== 'disconnect') {
    return false;
  }
  const isWhole = method === 'disconnect' || call.arguments.length === 0;
  return DROPPED.test(nearest) || (isWhole && CONNECTIONS.test(nearest));
}

function cleansUp(
  call: TSESTree.CallExpression,
  method: string,
  objects: readonly string[],
): boolean {
  return CLEAN_UPS.has(method) || isCleanUp(method) || letsGo(call, method, objects);
}

function showsStatus({ callee, arguments: [label] }: TSESTree.CallExpression): boolean {
  const object = objectOf(bare(callee));
  const node = object && bare(object);
  const isNode = node?.type === AST_NODE_TYPES.ThisExpression || LABELLED.has(nameOf(node));
  return isNode && label?.type === AST_NODE_TYPES.ObjectExpression;
}

function isQuietFunction(
  file: File,
  call: TSESTree.CallExpression,
  name: string | undefined,
): boolean {
  return (
    LOGGERS.has(name) ||
    TIMER_ENDS.has(name) ||
    isCleanUp(name ?? '') ||
    (REMOVERS.has(name) && isUpload(file, call.arguments[0]))
  );
}

function isQuietMethod(
  file: File,
  call: TSESTree.CallExpression,
  { method, objects }: { readonly method: string; readonly objects: readonly string[] },
): boolean {
  return (
    RECORDERS.has(method) ||
    objects.some((name) => METRIC_OBJECTS.has(name)) ||
    cleansUp(call, method, objects) ||
    (method === 'status' && showsStatus(call)) ||
    (REMOVERS.has(method) && isUpload(file, call.arguments[0]))
  );
}

export function isQuiet(file: File, call: TSESTree.CallExpression): boolean {
  const callee = bare(call.callee);
  const objects = objectNames(callee);
  if (objects.some((name) => LOGGERS.has(name))) {
    return true;
  }
  const method = namedMember(callee);
  if (method === undefined) {
    return isQuietFunction(file, call, nameOf(callee));
  }
  return sentOrLoadedBy(file, call) === undefined
    ? isQuietMethod(file, call, { method, objects })
    : onlyCloses(file, call);
}

export function isValue(file: File, node: CallLike): boolean {
  const callee = bare(node.callee);
  const shown = shownText(file, callee);
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return VALUE_OBJECTS.has(shown);
  }
  const [root = ''] = shown.split('.');
  return (
    !isNullish(callee) && !CHANGERS.has(shown) && (VALUE_ROOTS.has(root) || VALUE_CALLS.has(shown))
  );
}
