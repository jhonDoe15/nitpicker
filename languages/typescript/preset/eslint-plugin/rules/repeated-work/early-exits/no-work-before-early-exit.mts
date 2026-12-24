import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../typed/node-views.mts';
import { unwrapped } from '../../typed/syntax-views.mts';
import { someNode } from '../../collections/costly-forms/repeated-runs.mts';
import { isEarlyExit, isSettledAcrossAwait } from './early-guards.mts';
import { isCostly, isPureWork } from './pure-work.mts';
import { isGuardTest, isTypeQuery } from './type-queries.mts';
import { innermostRepeat } from '../support/loop-invariance.mts';
import { isSettled } from '../repeated-calls/call-shapes.mts';

const BRANCHING = new Set<string>([
  AST_NODE_TYPES.ConditionalExpression,
  AST_NODE_TYPES.LogicalExpression,
]);

function awaits(node: TSESTree.Node): boolean {
  return someNode(node, (child) => child.type === AST_NODE_TYPES.AwaitExpression);
}

type Binding = {
  readonly declarator: TSESTree.VariableDeclarator;
  readonly name: string;
  readonly init: TSESTree.Expression;
};

function soleConstant(declaration: TSESTree.VariableDeclaration): Binding | undefined {
  const [declarator] = declaration.declarations;
  if (
    declaration.kind !== 'const' ||
    declaration.declarations.length !== 1 ||
    declarator.id.type !== AST_NODE_TYPES.Identifier ||
    declarator.init === null ||
    BRANCHING.has(unwrapped(declarator.init).type)
  ) {
    return undefined;
  }
  return { declarator, name: declarator.id.name, init: declarator.init };
}

function statementAfter(declaration: TSESTree.VariableDeclaration): TSESTree.Node | undefined {
  const { parent } = declaration;
  if (parent.type !== AST_NODE_TYPES.BlockStatement && parent.type !== AST_NODE_TYPES.Program) {
    return undefined;
  }
  const statements: readonly TSESTree.Node[] = parent.body;
  return statements[statements.indexOf(declaration) + 1];
}

function isReadLater(sourceCode: SourceCode, declaration: TSESTree.VariableDeclaration): boolean {
  return sourceCode
    .getDeclaredVariables(declaration)
    .some((variable) =>
      variable.references.some((reference) => !reference.init && reference.isRead()),
    );
}

function skipsWork(
  sourceCode: SourceCode,
  declaration: TSESTree.VariableDeclaration,
  init: TSESTree.Expression,
  test: TSESTree.Expression,
): boolean {
  if (isTypeQuery(init) && innermostRepeat(declaration) !== undefined) {
    return isGuardTest(test);
  }
  return (
    isSettled(test) &&
    isCostly(sourceCode, init) &&
    isPureWork(sourceCode, init) &&
    (!awaits(init) || isSettledAcrossAwait(sourceCode, test))
  );
}

export const rule: TSESLint.RuleModule<'workBeforeExit'> = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'Disallow computing a value right before an early exit that leaves without reading it',
    },
    schema: [],
    messages: {
      workBeforeExit:
        '`{{name}}` is worked out before the early exit on the next line, which leaves without reading it, so every call that takes the exit pays for it and throws it away. Move the declaration below the exit; keep it here only if its error must be raised on that path too.',
    },
  },
  create(context) {
    const { sourceCode } = context;
    return {
      VariableDeclaration(declaration) {
        const binding = soleConstant(declaration);
        if (binding === undefined) {
          return;
        }
        const { declarator, name, init } = binding;
        const next = statementAfter(declaration);
        if (
          isReadLater(sourceCode, declaration) &&
          isEarlyExit(sourceCode, next, name) &&
          skipsWork(sourceCode, declaration, init, next.test)
        ) {
          context.report({ node: declarator, messageId: 'workBeforeExit', data: { name } });
        }
      },
    };
  },
};
