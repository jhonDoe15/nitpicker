import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../analysis/constant-resolution.mts';
import type { Context } from '../../security/security-values.mts';
import { nameOf, identifierName } from '../../typed/node-views.mts';
import { contains } from '../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../typed/syntax-views.mts';
import { cachedValue } from '../../../../../../../shared/values/caching/cached-value.mts';
import { chainArguments, type Call } from '../builders/chain-execution.mts';
import { resultTarget, takesPage } from './page-reads.mts';
import {
  descendants,
  isTestedLoop,
  type TestedLoop,
  type LoopNode,
  type VisitorKeys,
} from '../shapes/loop-shapes.mts';
import { isWholePart, withMadeValues } from '../parts/part-values.mts';
import { numberedPageNames } from './numbered-pages.mts';
import { isCountedPage } from './counted/counted-pages.mts';
import { passNodes } from '../bounded/pass-changes.mts';
import { bodyDeclaredNames, itemNames, referencedNames } from '../repeats/loop-names.mts';

type Variable = TSESLint.Scope.Variable;

const pagesByLoop = new WeakMap<LoopNode, Pages>();

function isCall(node: TSESTree.Node): node is Call {
  return (
    node.type === AST_NODE_TYPES.CallExpression ||
    node.type === AST_NODE_TYPES.TaggedTemplateExpression
  );
}

function measuresEmptiness(test: TSESTree.Node, name: string, visitorKeys: VisitorKeys): boolean {
  return descendants(test, visitorKeys, isFunction).some((node) => {
    const isLength =
      node.type === AST_NODE_TYPES.MemberExpression &&
      nameOf(node.property) === 'length' &&
      nameOf(node.object) === name;
    const isNegated =
      node.type === AST_NODE_TYPES.UnaryExpression &&
      node.operator === '!' &&
      nameOf(node.argument) === name;
    return isLength || isNegated;
  });
}

function leaves(node: TSESTree.Node, tested: ReadonlySet<string>, keys: VisitorKeys): boolean {
  return descendants(node, keys, isFunction).some(
    (each) =>
      each.type === AST_NODE_TYPES.BreakStatement ||
      each.type === AST_NODE_TYPES.ReturnStatement ||
      each.type === AST_NODE_TYPES.ThrowStatement ||
      (each.type === AST_NODE_TYPES.AssignmentExpression &&
        each.left.type === AST_NODE_TYPES.Identifier &&
        tested.has(each.left.name)),
  );
}

function endsOnEmpty(loop: TestedLoop, name: string, visitorKeys: VisitorKeys): boolean {
  const test = loop.test ?? undefined;
  const tested = test === undefined ? new Set<string>() : referencedNames(test, visitorKeys);
  if (test !== undefined && measuresEmptiness(test, name, visitorKeys)) {
    return true;
  }
  return descendants(loop.body, visitorKeys, isFunction).some((node) => {
    if (node.type === AST_NODE_TYPES.IfStatement) {
      return (
        measuresEmptiness(node.test, name, visitorKeys) &&
        leaves(node.consequent, tested, visitorKeys)
      );
    }
    return (
      node.type === AST_NODE_TYPES.AssignmentExpression &&
      node.left.type === AST_NODE_TYPES.Identifier &&
      tested.has(node.left.name) &&
      measuresEmptiness(node.right, name, visitorKeys)
    );
  });
}

function usesLoopState(call: Call, loop: LoopNode, visitorKeys: VisitorKeys): boolean {
  const bound = new Set([
    ...bodyDeclaredNames(loop, visitorKeys),
    ...itemNames({ loop, child: loop.body }, visitorKeys),
  ]);
  return chainArguments(call).some((argument) =>
    [...referencedNames(argument, visitorKeys)].some((name) => bound.has(name)),
  );
}

function drainedName(call: Call, loop: TestedLoop, visitorKeys: VisitorKeys): string | undefined {
  const name = identifierName(resultTarget(call));
  const drains =
    name !== undefined &&
    takesPage(call, visitorKeys) &&
    !usesLoopState(call, loop, visitorKeys) &&
    endsOnEmpty(loop, name, visitorKeys);
  return drains ? name : undefined;
}

type Pages = { readonly drained: readonly Variable[]; readonly walked: readonly Variable[] };

function pagesReadBy(call: Call, loop: TestedLoop, context: Context): Pages {
  const { visitorKeys } = context.sourceCode;
  const name = drainedName(call, loop, visitorKeys);
  const names = name === undefined ? numberedPageNames(call, loop, visitorKeys) : [name];
  const variables = names
    .map((each) => findVariable(context, call, each))
    .filter((variable) => variable !== undefined);
  return name === undefined
    ? { drained: [], walked: variables }
    : { drained: variables, walked: [] };
}

function readsPage({ drained: rows, walked }: Pages): boolean {
  return rows.length + walked.length > 0;
}

function pagesOf(loop: TestedLoop, context: Context): Pages {
  return cachedValue(pagesByLoop, loop, () => {
    const pages = descendants(loop.body, context.sourceCode.visitorKeys, isFunction)
      .filter(isCall)
      .map((call) => pagesReadBy(call, loop, context));
    const rows = pages.flatMap((page) => page.drained);
    const read = [...rows, ...pages.flatMap((page) => page.walked)];
    return { drained: rows, walked: withMadeValues(read, { loop, child: loop.body }, context) };
  });
}

function passesOn(call: Call, { drained: rows, walked }: Pages, context: Context): boolean {
  const inputs = chainArguments(call);
  function mentions(variable: Variable, taken: (identifier: TSESTree.Node) => boolean): boolean {
    return variable.references.some(
      ({ identifier }) => inputs.some((input) => contains(input, identifier)) && taken(identifier),
    );
  }
  return (
    rows.some((variable) => mentions(variable, () => true)) ||
    walked.some((variable) => mentions(variable, (identifier) => isWholePart(identifier, context)))
  );
}

export function isDrainCall(call: Call, loop: LoopNode | undefined, context: Context): boolean {
  if (!isTestedLoop(loop)) {
    return false;
  }
  const { visitorKeys } = context.sourceCode;
  const nodes = passNodes({ loop, child: loop.body }, visitorKeys);
  if (isCountedPage(call, { loop, nodes, visitorKeys })) {
    return true;
  }
  const pages = pagesOf(loop, context);
  return (
    readsPage(pages) &&
    (passesOn(call, pages, context) || readsPage(pagesReadBy(call, loop, context)))
  );
}
