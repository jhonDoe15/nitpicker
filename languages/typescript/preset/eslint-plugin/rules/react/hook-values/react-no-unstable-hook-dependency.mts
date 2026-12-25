import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { calleeNameOf, descendantsOf, hookName, isFunctionNode } from '../react-effects.mts';
import { usesReactCompiler } from '../support/package-facts.mts';
import { isLatched } from './effect-latch.mts';
import { freshHookValue, HOOK_NAME, type Kind, type Want } from './hook-freshness.mts';
import { parsedSource } from '../support/typed-sources.mts';

const { ScopeType } = TSESLint.Scope;

const EFFECT_HOOKS: ReadonlySet<string | undefined> = new Set(['useEffect', 'useLayoutEffect']);
const STATE_HOOKS: ReadonlySet<string | undefined> = new Set(['useState', 'useReducer']);
const REQUESTS = new Set(['fetch', 'sendBeacon']);
const MEMBERS = new Set([
  'pushState',
  'replaceState',
  'subscribe',
  'addEventListener',
  'then',
  'send',
]);
const ROUTERS: ReadonlySet<string | undefined> = new Set(['router', 'history', 'navigation']);
const MOVES = new Set(['push', 'replace']);
const stabilisers: Readonly<Record<Kind, string>> = {
  object: 'useMemo',
  array: 'useMemo',
  function: 'useCallback',
};

function isStateSetter(sourceCode: SourceCode, callee: TSESTree.Identifier): boolean {
  const definitions = variableNamed(sourceCode, callee)?.defs ?? [];
  return definitions.some((definition) => {
    if (definition.type !== TSESLint.Scope.DefinitionType.Variable) {
      return false;
    }
    const { id, init } = definition.node;
    const hook =
      init?.type === AST_NODE_TYPES.CallExpression ? calleeNameOf(init.callee) : undefined;
    return (
      id.type === AST_NODE_TYPES.ArrayPattern &&
      id.elements[1] === definition.name &&
      STATE_HOOKS.has(hook)
    );
  });
}

function isList(sourceCode: SourceCode, owner: TSESTree.Node): boolean {
  if (owner.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  return (variableNamed(sourceCode, owner)?.defs ?? []).some((definition) => {
    if (definition.type !== TSESLint.Scope.DefinitionType.Variable) {
      return false;
    }
    const { init } = definition.node;
    return (
      init?.type === AST_NODE_TYPES.ArrayExpression ||
      (init?.type === AST_NODE_TYPES.MemberExpression && nameOf(init.property) === 'current')
    );
  });
}

function onlyStored(call: TSESTree.Node, callback: TSESTree.Node): boolean {
  const around = ancestorsOf(call);
  return around
    .slice(0, around.indexOf(callback))
    .some(
      (each) => isFunctionNode(each) && each.parent.type === AST_NODE_TYPES.AssignmentExpression,
    );
}

function memberAction(
  sourceCode: SourceCode,
  callee: TSESTree.MemberExpression,
): string | undefined {
  const name = calleeNameOf(callee);
  if (name === undefined || MEMBERS.has(name) || REQUESTS.has(name)) {
    return name;
  }
  const owner = isList(sourceCode, callee.object) ? undefined : nameOf(callee.object);
  return MOVES.has(name) && ROUTERS.has(owner) ? name : undefined;
}

function actionOf(sourceCode: SourceCode, node: TSESTree.Node): string | undefined {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const { callee } = node;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    const { name } = callee;
    return REQUESTS.has(name) || isStateSetter(sourceCode, callee) ? name : undefined;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression
    ? memberAction(sourceCode, callee)
    : undefined;
}

function wantedOf(
  pattern: TSESTree.BindingName,
  identifier: TSESTree.Node,
): { want: Want } | undefined {
  if (pattern.type === AST_NODE_TYPES.Identifier) {
    return { want: undefined };
  }
  if (pattern.type === AST_NODE_TYPES.ArrayPattern) {
    const index = pattern.elements.findIndex((element) => element === identifier);
    return index === -1 ? undefined : { want: index };
  }
  const property = pattern.properties.find(
    (each) => each.type === AST_NODE_TYPES.Property && !each.computed && each.value === identifier,
  );
  const key = property?.type === AST_NODE_TYPES.Property ? nameOf(property.key) : undefined;
  return key === undefined ? undefined : { want: key };
}

function atModuleLevel(sourceCode: SourceCode, name: TSESTree.Identifier): boolean {
  const scope = variableNamed(sourceCode, name)?.scope.type;
  return scope === undefined || scope === ScopeType.module || scope === ScopeType.global;
}

function calledHook(
  sourceCode: SourceCode,
  { init, parent }: TSESTree.VariableDeclarator,
): string | undefined {
  if (
    parent.kind !== 'const' ||
    init?.type !== AST_NODE_TYPES.CallExpression ||
    init.callee.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  const { callee } = init;
  return HOOK_NAME.test(callee.name) && atModuleLevel(sourceCode, callee) ? callee.name : undefined;
}

type HookCall = { readonly hook: string; readonly want: Want };

function hookBehind(sourceCode: SourceCode, dependency: TSESTree.Identifier): HookCall | undefined {
  const definitions = variableNamed(sourceCode, dependency)?.defs ?? [];
  const [definition] = definitions;
  if (definitions.length !== 1 || definition?.type !== TSESLint.Scope.DefinitionType.Variable) {
    return undefined;
  }
  const hook = calledHook(sourceCode, definition.node);
  const wanted = wantedOf(definition.node.id, definition.name);
  return hook === undefined || wanted === undefined ? undefined : { hook, ...wanted };
}

type Effect = { readonly action: string; readonly listed: readonly TSESTree.Identifier[] };

function actingEffect(sourceCode: SourceCode, node: TSESTree.CallExpression): Effect | undefined {
  const hook = hookName(sourceCode, node.callee);
  const [callback, listed] = node.arguments;
  if (
    !EFFECT_HOOKS.has(hook) ||
    callback === undefined ||
    !isFunctionNode(callback) ||
    listed?.type !== AST_NODE_TYPES.ArrayExpression
  ) {
    return undefined;
  }
  const inside = descendantsOf(callback).toSorted(
    (first, second) => first.range[0] - second.range[0] || second.range[1] - first.range[1],
  );
  const action = inside
    .filter((each) => !onlyStored(each, callback))
    .flatMap((each) => actionOf(sourceCode, each) ?? [])[0];
  return action === undefined || isLatched(sourceCode, inside, descendantsOf)
    ? undefined
    : {
        action,
        listed: listed.elements.filter(
          (each): each is TSESTree.Identifier => each?.type === AST_NODE_TYPES.Identifier,
        ),
      };
}

export const rule: TSESLint.RuleModule<'unstableDependency'> = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Disallow effect dependencies that a project hook builds anew on every render',
    },
    schema: [],
    messages: {
      unstableDependency:
        '`{{hook}}` returns a new {{kind}} on every render, so `{{name}}` changes every time and this effect, which calls `{{action}}`, runs after every render. Wrap the value in `{{stabiliser}}` inside `{{hook}}`, or depend on the fields the effect reads.',
    },
  },
  create(context) {
    const { sourceCode, filename } = context;
    let parsed: ReturnType<typeof parsedSource> | undefined;
    return {
      CallExpression(node: TSESTree.CallExpression) {
        const effect = actingEffect(sourceCode, node);
        for (const dependency of effect?.listed ?? []) {
          const behind = hookBehind(sourceCode, dependency);
          if (behind === undefined) {
            continue;
          }
          parsed ??= parsedSource(filename, sourceCode.text);
          const kind = freshHookValue(parsed, behind.hook, behind.want);
          if (kind !== undefined && !usesReactCompiler(filename)) {
            context.report({
              node: dependency,
              messageId: 'unstableDependency',
              data: {
                hook: behind.hook,
                kind,
                name: dependency.name,
                action: effect?.action,
                stabiliser: stabilisers[kind],
              },
            });
          }
        }
      },
    };
  },
};
