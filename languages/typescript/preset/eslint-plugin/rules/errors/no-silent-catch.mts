import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { caughtReferences, inCatchScope, isUse } from './catch-handling/catch-shapes.mts';
import {
  type Assignment,
  isErrorResponse,
  isFailureReturn,
  passesNewError,
  patternNames,
  recordsOutside,
} from './catch-handling/handling-shapes.mts';

type Handling = {
  readonly handler: TSESTree.CatchClause;
  readonly declared: Set<string>;
  readonly assignments: Assignment[];
  handled: boolean;
};

export const rule: TSESLint.RuleModule<'silent'> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Require a catch clause to throw, return a failure result or answer with an error, not only log or discard the failure',
    },
    schema: [],
    messages: {
      silent:
        "This catch discards the failure: logging it, voiding it or returning a default is not handling it. Rethrow an Error subclass with `{ cause: error }`, return a failure result (`return { kind: 'malformed-json' }`), or answer with an error response. An exception fits only when dropping it is intended.",
    },
  },
  create(context) {
    const sourceCode = context.sourceCode;
    const open: (Handling | 'boundary')[] = [];
    const markHandled = (node: TSESTree.Node): void => {
      for (const entry of open.toReversed()) {
        if (entry === 'boundary') {
          return;
        }
        if (inCatchScope(node, entry.handler)) {
          entry.handled = true;
        }
      }
    };
    const recordAssignment = (node: Assignment): void => {
      for (const entry of open.toReversed()) {
        if (entry === 'boundary') {
          return;
        }
        if (inCatchScope(node, entry.handler)) {
          entry.assignments.push(node);
        }
      }
    };
    const declare = (names: string[]): void => {
      for (const entry of open) {
        if (entry !== 'boundary') {
          names.forEach((name) => entry.declared.add(name));
        }
      }
    };
    const enterBoundary = (): void => {
      open.push('boundary');
    };
    const exitBoundary = (): void => {
      open.pop();
    };

    return {
      FunctionDeclaration(node) {
        declare(patternNames(node.id));
        enterBoundary();
      },
      FunctionExpression: enterBoundary,
      ArrowFunctionExpression: enterBoundary,
      ClassDeclaration(node) {
        declare(patternNames(node.id));
        enterBoundary();
      },
      ClassExpression: enterBoundary,
      'FunctionDeclaration:exit': exitBoundary,
      'FunctionExpression:exit': exitBoundary,
      'ArrowFunctionExpression:exit': exitBoundary,
      'ClassDeclaration:exit': exitBoundary,
      'ClassExpression:exit': exitBoundary,
      CatchClause(node) {
        open.push({
          handler: node,
          declared: new Set(patternNames(node.param)),
          assignments: [],
          handled: false,
        });
      },
      VariableDeclarator(node) {
        declare(patternNames(node.id));
      },
      ThrowStatement: markHandled,
      ReturnStatement(node) {
        if (isFailureReturn(node)) {
          markHandled(node);
        }
      },
      CallExpression(node) {
        if (isErrorResponse(node) || passesNewError(node)) {
          markHandled(node);
        }
      },
      AssignmentExpression: recordAssignment,
      UpdateExpression: recordAssignment,
      'CatchClause:exit'(node) {
        const entry = open.pop();
        const used = caughtReferences(sourceCode, node).some((reference) => isUse(reference, node));
        const recorded =
          entry !== undefined &&
          entry !== 'boundary' &&
          entry.assignments.some((assignment) => recordsOutside(assignment, entry.declared));
        if (entry !== undefined && entry !== 'boundary' && !(entry.handled || recorded || used)) {
          context.report({ node, messageId: 'silent' });
        }
      },
    };
  },
};
