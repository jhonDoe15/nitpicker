import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  isFunctionNode,
  resolveConstant,
  soleDefinition,
} from '../../../analysis/constant-resolution.mts';
import { appendAll } from '../../../../../../../../shared/lists/lists.mts';
import { matches } from '../../../lifecycles/shared/scopes.mts';
import {
  memberName,
  namespaceMember,
  staticKey,
  unwrapped,
} from '../../../security/security-values.mts';
import { ancestorsOf } from '../../../typed/node-views.mts';
import type { ChainScope } from '../../chains/chain-libraries.mts';
import { chainSteps, type Step } from '../../query-chains.mts';
import { growthsOf } from '../grown-lists.mts';
import { sameSizeSource } from '../same-size.mts';
import { onlyGetsChunks } from './chunk-callers.mts';
import { isLimit } from './chunks.mts';
import { isImportedConstant } from './fixed-lists.mts';
import { parsesLimitedList } from './parsed-lists.mts';

type MaybeNode = TSESTree.Node | undefined;
type Parts = readonly TSESTree.Node[] | undefined;
type Path = readonly string[];
type Origin = { readonly node: TSESTree.Node; readonly path: Path };

const { DefinitionType } = TSESLint.Scope;
const LIMITS = new Set<string | undefined>(['limit', 'take']);
const FIND = /^find/u;
const PAIR = /AndCount(?:All)?$/u;
const ROWS = new Set(['0', 'rows']);
const GROWING = 'flatMap';
const MAX_ORIGINS = 12;

function limitsOptions(scope: ChainScope, step: Step): boolean {
  return step.call.arguments.some((argument) => {
    const options = unwrapped(resolveConstant(scope.context, argument));
    const limit =
      options.type === AST_NODE_TYPES.ObjectExpression
        ? options.properties.find((property) => LIMITS.has(staticKey(property)))
        : undefined;
    return limit?.type === AST_NODE_TYPES.Property && isLimit(limit.value);
  });
}

function isLimitedQuery(scope: ChainScope, call: TSESTree.CallExpression): boolean {
  const { steps } = chainSteps(call);
  const isLimited =
    steps.some((step) => LIMITS.has(step.name) && isLimit(step.call.arguments[0])) ||
    steps.some((step) => matches(FIND, step.name) && limitsOptions(scope, step));
  return isLimited && !steps.some((step) => step.name === 'then' || step.name === GROWING);
}

function patternStep(child: TSESTree.Node): Path | undefined {
  const { parent } = child;
  if (parent?.type === AST_NODE_TYPES.Property) {
    return [String(staticKey(parent))];
  }
  if (parent?.type === AST_NODE_TYPES.ArrayPattern) {
    return [String(parent.elements.findIndex((element) => element === child))];
  }
  return parent?.type === AST_NODE_TYPES.RestElement ? undefined : [];
}

function patternPath(name: TSESTree.Node, declarator: TSESTree.Node): Path | undefined {
  const levels = [name, ...ancestorsOf(name)];
  const inside = levels.slice(0, levels.indexOf(declarator));
  const steps = inside.map((child) => patternStep(child));
  const known = steps.filter((step) => step !== undefined);
  return known.length === steps.length ? known.flat().toReversed() : undefined;
}

function declaredOrigin(
  scope: ChainScope,
  name: TSESTree.Identifier,
  path: Path,
): Origin | undefined {
  const definition = soleDefinition(scope.context, name);
  if (definition?.type !== DefinitionType.Variable || definition.parent.kind !== 'const') {
    return undefined;
  }
  const { init } = definition.node;
  const inside = patternPath(definition.name, definition.node);
  return init === null || inside === undefined
    ? undefined
    : { node: init, path: [...inside, ...path] };
}

function isEmptyList(node: TSESTree.Node): boolean {
  const target = unwrapped(node);
  return target.type === AST_NODE_TYPES.ArrayExpression && target.elements.length === 0;
}

function otherChoice(node: TSESTree.Node): MaybeNode {
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    return isEmptyList(node.right) ? node.left : undefined;
  }
  if (node.type !== AST_NODE_TYPES.ConditionalExpression) {
    return undefined;
  }
  const { consequent, alternate } = node;
  const filled = isEmptyList(consequent) ? alternate : undefined;
  return isEmptyList(alternate) ? consequent : filled;
}

function parallelOrigin(node: TSESTree.Node, [index, ...path]: Path): Origin | undefined {
  const list =
    node.type === AST_NODE_TYPES.CallExpression && namespaceMember(node, 'Promise') === 'all'
      ? unwrapped(node.arguments[0])
      : undefined;
  const element =
    list?.type === AST_NODE_TYPES.ArrayExpression ? list.elements[Number(index)] : undefined;
  return element ? { node: element, path } : undefined;
}

function keptOrigin(node: TSESTree.Node): MaybeNode {
  const isGrowing =
    node.type === AST_NODE_TYPES.CallExpression && chainSteps(node).steps.at(-1)?.name === GROWING;
  return isGrowing ? undefined : sameSizeSource(node);
}

function originOf(scope: ChainScope, { node, path }: Origin): Origin | undefined {
  if (node.type === AST_NODE_TYPES.AwaitExpression) {
    return { node: node.argument, path };
  }
  if (node.type === AST_NODE_TYPES.Identifier) {
    return declaredOrigin(scope, node, path);
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    const name = memberName(node);
    return name === undefined ? undefined : { node: node.object, path: [name, ...path] };
  }
  const chosen = otherChoice(node) ?? (path.length === 0 ? keptOrigin(node) : undefined);
  return chosen === undefined ? parallelOrigin(node, path) : { node: chosen, path };
}

function holdsRows(call: TSESTree.CallExpression, [field, ...others]: Path): boolean {
  const name = chainSteps(call).steps.at(-1)?.name;
  return others.length === 0 && (field === undefined || (matches(PAIR, name) && ROWS.has(field)));
}

function isLimitedOrigin(scope: ChainScope, { node, path }: Origin): boolean {
  if (path.length === 0 && isImportedConstant(scope.context, node)) {
    return true;
  }
  if (node.type === AST_NODE_TYPES.Identifier) {
    return path.length === 0 && onlyGetsChunks(scope.context, node);
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    ((holdsRows(node, path) && isLimitedQuery(scope, node)) || parsesLimitedList(scope, node, path))
  );
}

function spreadParts({ elements }: TSESTree.ArrayExpression): Parts {
  const spreads = elements.filter((element) => element?.type === AST_NODE_TYPES.SpreadElement);
  const isCopy = elements.length === 1 && spreads.length === 1;
  return isCopy || elements.length === 0 ? undefined : spreads.map(({ argument }) => argument);
}

function grownParts(scope: ChainScope, name: TSESTree.Identifier): Parts {
  const growths = growthsOf(scope.context, name);
  return growths.some(({ isUnlimited }) => isUnlimited)
    ? undefined
    : growths.flatMap(({ added }) => added);
}

/**
 * The other lists that decide the size of `array`, when it gets its own limit where it comes from: a query, a
 * schema or the callers. `undefined` when nothing limits it.
 */
export function limitedParts(scope: ChainScope, array: TSESTree.Node): Parts {
  const origins: Origin[] = [{ node: unwrapped(array), path: [] }];
  const parts: TSESTree.Node[] = [];
  for (const origin of origins) {
    const { node } = origin;
    const grown = node.type === AST_NODE_TYPES.Identifier ? grownParts(scope, node) : [];
    if (grown === undefined) {
      return undefined;
    }
    appendAll(parts, grown);
    if (isLimitedOrigin(scope, origin)) {
      return parts;
    }
    const isList = node.type === AST_NODE_TYPES.ArrayExpression && origin.path.length === 0;
    const spread = isList ? spreadParts(node) : undefined;
    if (spread !== undefined) {
      return [...parts, ...spread];
    }
    const next = originOf(scope, origin);
    if (next !== undefined && origins.length < MAX_ORIGINS) {
      origins.push({ ...next, node: unwrapped(next.node) });
    }
  }
  return undefined;
}
