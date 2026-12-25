import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isEntryOfListedBase, isListedConstant } from '../analysis/node/listed-entries.mts';
import { isPathBuilder } from '../analysis/node/listed-entry-sources.mts';
import {
  importedCalleeName,
  moduleBindings,
  type ModuleBindings,
} from '../analysis/subprocess-calls.mts';
import { depthFirst } from '../../../../../../shared/traversal.mts';
import { CONTAINMENT_WRAPPERS, isContained } from './path-containment.mts';
import { dotsSurround } from './containment/dot-segments.mts';
import { boundValues, isTainted, MAX_TAINT_STEPS, type Scope } from './taint/path-taint.mts';
import { unwrapOf } from '../typed/syntax-views.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';

type Node = TSESTree.Node;

type Segment = {
  readonly base: Node | undefined;
  readonly segment: Node | undefined;
  readonly dotFreeIsSafe: boolean;
};

const JOINED_TEMPLATE_PARTS = 3;
const FS_MODULES = new Set(['fs', 'node:fs', 'fs/promises', 'node:fs/promises']);
const PATH_MODULES = new Set(['path', 'node:path', 'path/posix', 'node:path/posix']);
const TWO_PATH_FUNCTIONS = new Set(
  ['rename', 'copyFile', 'cp', 'symlink', 'link'].flatMap((name) => [name, `${name}Sync`]),
);
const FS_FUNCTIONS = new Set(
  [
    'readFile',
    'writeFile',
    'appendFile',
    'readdir',
    'unlink',
    'rm',
    'rmdir',
    'stat',
    'lstat',
    'access',
    'exists',
    'mkdir',
    'open',
    'opendir',
    'readlink',
    'realpath',
    'truncate',
    'chmod',
    'chown',
    'utimes',
    'createReadStream',
  ]
    .flatMap((name) => [name, `${name}Sync`])
    .concat(['createWriteStream', 'watch', ...TWO_PATH_FUNCTIONS]),
);
const RESPONSE_SINKS = new Set(['sendFile']);
const RESOLVE = 'resolve';
const PATH_BUILDERS = new Set(['join', RESOLVE, 'normalize']);

export function isConcatenation(node: Node): node is TSESTree.BinaryExpression {
  return node.type === AST_NODE_TYPES.BinaryExpression && node.operator === '+';
}

function concatenationOperands(node: Node): Node[] {
  return isConcatenation(node) ? [node.left, node.right] : [];
}

function concatenated(expression: Node): Node[] {
  const leaves = [...depthFirst<Node>(expression, concatenationOperands)];
  return leaves.filter((node) => !isConcatenation(node));
}

function pathParts(scope: Scope, node: Node): readonly (Node | undefined)[] | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    const callee = importedCalleeName(node.callee, scope.pathModule);
    const builds = callee !== undefined && PATH_BUILDERS.has(callee);
    return builds ? node.arguments : undefined;
  }
  if (node.type === AST_NODE_TYPES.TemplateLiteral) {
    const startsWithText = node.quasis[0]?.value.cooked !== '';
    return startsWithText ? [undefined, ...node.expressions] : node.expressions;
  }
  return isConcatenation(node) ? concatenated(node) : undefined;
}

function isTaintedSegment(scope: Scope, { base, segment, dotFreeIsSafe }: Segment): boolean {
  return (
    segment !== undefined &&
    !isListedConstant(scope, segment) &&
    !isEntryOfListedBase(scope, base, segment) &&
    isTainted(scope, segment, dotFreeIsSafe)
  );
}

function isDirectoryJoin(scope: Scope, node: Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression || !isPathBuilder(scope, node)) {
    return false;
  }
  const callee = importedCalleeName(node.callee, scope.pathModule);
  return callee !== undefined && ['join', RESOLVE].includes(callee);
}

function isSimpleTemplate(node: Node): boolean {
  return (
    node.type === AST_NODE_TYPES.TemplateLiteral &&
    node.quasis.length === JOINED_TEMPLATE_PARTS &&
    node.quasis[0]?.value.cooked === '' &&
    node.quasis[1]?.value.cooked === '/' &&
    node.quasis[2]?.value.cooked === ''
  );
}

type PathParts = readonly (Node | undefined)[] | undefined;

function listedEntryBase(scope: Scope, node: Node, parts: PathParts): Node | undefined {
  const joins = parts?.length === 2 && isDirectoryJoin(scope, node);
  return joins || isSimpleTemplate(node) ? parts?.[0] : undefined;
}

function resolvesPath(scope: Scope, node: Node): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    importedCalleeName(node.callee, scope.pathModule) === RESOLVE
  );
}

function hasTaintedPart(scope: Scope, node: Node, parts: PathParts): boolean {
  const dotFreeIsSafe = !(resolvesPath(scope, node) || dotsSurround(node));
  const base = listedEntryBase(scope, node, parts);
  return (parts ?? [])
    .slice(1)
    .some((segment) => isTaintedSegment(scope, { base, segment, dotFreeIsSafe }));
}

function isUnsafeBuild(scope: Scope, expression: Node): boolean {
  const pending = [expression];
  for (const current of pending) {
    const node = unwrapOf(current, CONTAINMENT_WRAPPERS);
    const parts = node.type === AST_NODE_TYPES.Identifier ? undefined : pathParts(scope, node);
    if (hasTaintedPart(scope, node, parts)) {
      return true;
    }
    if (pending.length < MAX_TAINT_STEPS) {
      const next =
        node.type === AST_NODE_TYPES.Identifier ? boundValues(scope.sourceCode, node) : parts;
      appendAll(
        pending,
        (next ?? []).flatMap((item) => (item === undefined ? [] : [item])),
      );
    }
  }
  return false;
}

function fsBindings(program: TSESTree.Program): ModuleBindings {
  const bindings = moduleBindings(program, FS_MODULES);
  for (const [local, imported] of bindings.named) {
    if (imported === 'promises') {
      bindings.namespaces.add(local);
    }
  }
  return bindings;
}

function sinkPaths(call: TSESTree.CallExpression, fs: ModuleBindings): Node[] {
  const name = importedCalleeName(call.callee, fs);
  if (name !== undefined && FS_FUNCTIONS.has(name)) {
    return call.arguments.slice(0, TWO_PATH_FUNCTIONS.has(name) ? 2 : 1);
  }
  const isResponseSink =
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    !call.callee.computed &&
    RESPONSE_SINKS.has(call.callee.property.name);
  return isResponseSink ? call.arguments.slice(0, 1) : [];
}

export const rule: TSESLint.RuleModule<'unsafePath'> = {
  meta: {
    type: 'problem',
    docs: { description: 'Require a containment check when a file path is built from a parameter' },
    schema: [],
    messages: {
      unsafePath:
        "A path built from a parameter can leave the base directory with `../`. Resolve it into a variable and check containment on that variable in an `if` that returns or throws: `const full = path.resolve(base, name); if (!full.startsWith(base + path.sep)) { return { kind: 'outside-base' }; }`. An exception fits only when the parameter is a fixed file name.",
    },
  },
  create(context) {
    const sourceCode = context.sourceCode;
    let fs: ModuleBindings = { named: new Map(), namespaces: new Set() };
    const scope: Scope = {
      context,
      sourceCode,
      fs,
      pathModule: { named: new Map(), namespaces: new Set() },
    };

    function isUnsafeSink(node: TSESTree.CallExpression, argument: Node): boolean {
      return isUnsafeBuild(scope, argument) && !isContained(scope, node, argument);
    }

    return {
      Program(node) {
        fs = fsBindings(node);
        scope.fs = fs;
        scope.pathModule = moduleBindings(node, PATH_MODULES);
      },
      CallExpression(node) {
        if (sinkPaths(node, fs).some((argument) => isUnsafeSink(node, argument))) {
          context.report({ node, messageId: 'unsafePath' });
        }
      },
    };
  },
};
