import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { chainOf, nameOf } from '../../../typed/node-views.mts';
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
const METRICS = new Set(['inc', 'dec', 'observe']);
const METRIC_OBJECTS = new Set(['metrics', 'statsd', 'telemetry']);
const CLEAN_UPS = new Set([
  'release',
  'close',
  'end',
  'off',
  'removeListener',
  'removeEventListener',
  '$disconnect',
  'endSession',
]);
const CLEAN_UP =
  /^(?:cleanup|clean_up|teardown|dispose|release|releaselock|releaseconnection|releaseclient|unlock)$/iu;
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

function isQuietFunction(
  file: File,
  call: TSESTree.CallExpression,
  name: string | undefined,
): boolean {
  return (
    LOGGERS.has(name) ||
    TIMER_ENDS.has(name) ||
    CLEAN_UP.test(name ?? '') ||
    (REMOVERS.has(name) && isUpload(file, call.arguments[0]))
  );
}

function isQuietMethod(
  file: File,
  call: TSESTree.CallExpression,
  { method, objects }: { readonly method: string; readonly objects: readonly string[] },
): boolean {
  return (
    METRICS.has(method) ||
    method === 'log' ||
    CLEAN_UPS.has(method) ||
    CLEAN_UP.test(method) ||
    objects.some((name) => METRIC_OBJECTS.has(name)) ||
    (method === 'destroy' && objects.slice(0, 1).some((name) => DROPPED.test(name))) ||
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
