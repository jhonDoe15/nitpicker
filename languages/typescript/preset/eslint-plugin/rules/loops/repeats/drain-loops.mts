import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { nameOf, identifierName } from '../../typed/node-views.mts';
import { isFunction } from '../../typed/syntax-views.mts';
import { cachedValue } from '../../../../../../../shared/values/caching/cached-value.mts';
import { chainArguments, type Call } from '../builders/chain-execution.mts';
import { resultTarget, takesPage } from '../builders/page-reads.mts';
import {
  descendants,
  isTestedLoop,
  type TestedLoop,
  type LoopNode,
  type VisitorKeys,
} from '../shapes/loop-shapes.mts';
import { numberedPageNames } from '../bounded/numbered-pages.mts';
import { bodyDeclaredNames, itemNames, referencedNames } from './loop-names.mts';

const drained = new WeakMap<LoopNode, ReadonlySet<string>>();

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

function pageNames(call: Call, loop: TestedLoop, visitorKeys: VisitorKeys): readonly string[] {
  const name = drainedName(call, loop, visitorKeys);
  return name === undefined ? numberedPageNames(call, loop, visitorKeys) : [name];
}

function drainResults(loop: TestedLoop, visitorKeys: VisitorKeys): ReadonlySet<string> {
  return cachedValue(drained, loop, () => {
    const names = descendants(loop.body, visitorKeys, isFunction)
      .filter(isCall)
      .flatMap((call) => pageNames(call, loop, visitorKeys));
    return new Set(names);
  });
}

export function isDrainCall(call: Call, loop: LoopNode | undefined, context: Context): boolean {
  if (!isTestedLoop(loop)) {
    return false;
  }
  const { visitorKeys } = context.sourceCode;
  const results = drainResults(loop, visitorKeys);
  if (results.size === 0) {
    return false;
  }
  const passesPage = chainArguments(call).some((argument) =>
    [...referencedNames(argument, visitorKeys)].some((name) => results.has(name)),
  );
  return passesPage || pageNames(call, loop, visitorKeys).length > 0;
}
