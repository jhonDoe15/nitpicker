import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { allNodes, methodCallOn } from '../../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction, unwrapped } from '../../../typed/syntax-views.mts';
import { endsHere, factsAt, type Fact } from '../guards/known-facts.mts';
import { isKnownEmpty, listNamed } from '../guards/list-lengths.mts';
import { statementsOf } from '../guards/statements.mts';
import { onlyReads, type Variable } from '../guards/unchanged-lists.mts';
import { clearFlagOf } from '../guards/flags.mts';
import type { Walk } from './walks.mts';

type Filling = { readonly push: TSESTree.CallExpression; readonly walk: Walk };
type Search = Filling & { readonly sourceCode: SourceCode; readonly at: TSESTree.Node };

const LOOPS = /^(?:For|While|DoWhile)\w*Statement$/u;

function isOnlyFilledBefore({ references }: Variable, check: TSESTree.Node): boolean {
  return references
    .filter(({ identifier, init }) => init !== true && identifier.range[0] < check.range[0])
    .every(({ identifier }) => onlyReads(identifier) || methodCallOn(identifier)?.name === 'push');
}

function holdsAfter({ sourceCode, walk, at }: Search, isClear: (fact: Fact) => boolean): boolean {
  return factsAt(sourceCode, at).some(
    (fact) => fact.since.range[0] >= walk.node.range[1] && isClear(fact),
  );
}

function pushedTo(sourceCode: SourceCode, value: TSESTree.Node): Variable | undefined {
  const callee = value.type === AST_NODE_TYPES.CallExpression ? value.callee : undefined;
  return callee?.type === AST_NODE_TYPES.MemberExpression &&
    methodCallOn(callee.object)?.name === 'push'
    ? listNamed(sourceCode, callee.object)
    : undefined;
}

function isRecordedBy(search: Search, statement: TSESTree.Node): boolean {
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    return false;
  }
  const { sourceCode } = search;
  const value = unwrapped(statement.expression);
  const errors = pushedTo(sourceCode, value);
  if (errors !== undefined) {
    return holdsAfter(
      search,
      (fact) => isKnownEmpty(sourceCode, fact, errors) && isOnlyFilledBefore(errors, fact.since),
    );
  }
  const isClear = clearFlagOf(sourceCode, value);
  return isClear !== undefined && holdsAfter(search, isClear);
}

function isRecorded(search: Search, statements: readonly TSESTree.Node[]): boolean {
  return statements.some((statement) => isRecordedBy(search, statement));
}

function loopLeftBy(skip: TSESTree.ContinueStatement): TSESTree.Node | undefined {
  const { label } = skip;
  const around = ancestorsOf(skip);
  return label === null
    ? around.find(({ type }) => LOOPS.test(type))
    : around.find(
        (node) =>
          node.parent?.type === AST_NODE_TYPES.LabeledStatement &&
          node.parent.label.name === label.name,
      );
}

function skipsPass({ walk }: Search, node: TSESTree.Node): boolean {
  const pass = walk.body.parent;
  if (node.type === AST_NODE_TYPES.ReturnStatement) {
    return pass !== undefined && isFunction(pass) && ancestorsOf(node).find(isFunction) === pass;
  }
  return node.type === AST_NODE_TYPES.ContinueStatement && loopLeftBy(node) === walk.node;
}

function isSkipRecorded(search: Search, skip: TSESTree.Node): boolean {
  const siblings = statementsOf(skip.parent);
  return isRecorded(
    search,
    siblings.filter(({ range }) => range[1] <= skip.range[0]),
  );
}

function isBranchKept(search: Search, choice: TSESTree.IfStatement): boolean {
  const holds = search.push.range[0] < choice.consequent.range[1];
  const other = holds ? choice.alternate : choice.consequent;
  if (other === null) {
    return false;
  }
  const statements = other.type === AST_NODE_TYPES.BlockStatement ? other.body : [other];
  const last = statements.at(-1);
  const isLeft = last !== undefined && !skipsPass(search, last);
  return (isLeft && endsHere(search.sourceCode, other)) || isRecorded(search, statements);
}

export function keepsEveryElement(
  sourceCode: SourceCode,
  filling: Filling,
  at: TSESTree.Node,
): boolean {
  const search = { ...filling, sourceCode, at };
  const { push, walk } = filling;
  const choices = ancestorsOf(push).filter(
    (outer): outer is TSESTree.IfStatement =>
      outer.type === AST_NODE_TYPES.IfStatement && outer.range[0] >= walk.body.range[0],
  );
  const skips = allNodes(walk.body).filter(
    (node) => node.range[0] < push.range[0] && skipsPass(search, node),
  );
  return (
    choices.every((choice) => isBranchKept(search, choice)) &&
    skips.every((skip) => isSkipRecorded(search, skip))
  );
}
