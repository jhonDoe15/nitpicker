import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import { caughtReferences } from './catch-handling/catch-shapes.mts';
import { isUsed } from './silent-catch/flow.mts';
import { patternNames } from './silent-catch/support/names.mts';
import { fallsThroughToFailure } from './silent-catch/answers/after-try.mts';
import { onlyParsesText } from './silent-catch/parse.mts';
import { retriesUntilFlagFlips } from './silent-catch/support/retry-loops.mts';
import {
  endsOrThrows,
  keepsFailure,
  recovers,
  returnsSecondSource,
  tellsListener,
} from './silent-catch/recovery.mts';
import type { SourceCode } from '../typed/node-views.mts';
import {
  type Assignment,
  isErrorResponse,
  isFailureReturn,
  passesNewError,
  recordsOutside,
} from './catch-handling/handling-shapes.mts';
import { isBooleanFailureReturn, recordsFailureState } from './catch-handling/failure-signals.mts';

type Handling = {
  readonly declared: Set<string>;
  readonly assignments: Assignment[];
  handled: boolean;
};

const BOUNDARY = 'boundary';

type Entry = Handling | typeof BOUNDARY;

function enclosingHandlings(open: readonly Entry[]): Handling[] {
  return open
    .slice(open.lastIndexOf(BOUNDARY) + 1)
    .filter((entry): entry is Handling => entry !== BOUNDARY);
}

function markHandled(open: readonly Entry[]): void {
  for (const entry of enclosingHandlings(open)) {
    entry.handled = true;
  }
}

function recordAssignment(open: readonly Entry[], node: Assignment): void {
  for (const entry of enclosingHandlings(open)) {
    entry.assignments.push(node);
  }
}

function declare(open: readonly Entry[], names: readonly string[]): void {
  const handlings = open.filter((entry): entry is Handling => entry !== BOUNDARY);
  for (const name of names) {
    for (const entry of handlings) {
      entry.declared.add(name);
    }
  }
}

function isSilent(entry: Entry | undefined, used: boolean): boolean {
  return (
    entry !== undefined &&
    entry !== BOUNDARY &&
    !entry.handled &&
    !used &&
    !entry.assignments.some((assignment) => recordsOutside(assignment, entry.declared))
  );
}

function scopeVisitors(open: Entry[]): TSESLint.RuleListener {
  function enterBoundary(): void {
    open.push(BOUNDARY);
  }
  function exitBoundary(): void {
    open.pop();
  }
  return {
    FunctionDeclaration(node) {
      declare(open, patternNames(node.id ?? undefined));
      enterBoundary();
    },
    FunctionExpression: enterBoundary,
    ArrowFunctionExpression: enterBoundary,
    ClassDeclaration(node) {
      declare(open, patternNames(node.id ?? undefined));
      enterBoundary();
    },
    ClassExpression: enterBoundary,
    'FunctionDeclaration:exit': exitBoundary,
    'FunctionExpression:exit': exitBoundary,
    'ArrowFunctionExpression:exit': exitBoundary,
    'ClassDeclaration:exit': exitBoundary,
    'ClassExpression:exit': exitBoundary,
    VariableDeclarator(node) {
      declare(open, patternNames(node.id));
    },
  };
}

function reportsFailure(node: TSESTree.CallExpression): boolean {
  return (
    isErrorResponse(node) ||
    passesNewError(node) ||
    recordsFailureState(node) ||
    keepsFailure(node) ||
    tellsListener(node) ||
    endsOrThrows(node)
  );
}

function recoversOnReturn(sourceCode: SourceCode, node: TSESTree.ReturnStatement): boolean {
  const handler = ancestorsOf(node).find((outer) => outer.type === AST_NODE_TYPES.CatchClause);
  return (
    recovers(sourceCode, node) ||
    (handler !== undefined && returnsSecondSource(sourceCode, node, handler))
  );
}

function handlingVisitors(open: Entry[], sourceCode: SourceCode): TSESLint.RuleListener {
  return {
    CatchClause(node) {
      open.push({
        declared: new Set(patternNames(node.param ?? undefined)),
        assignments: [],
        handled: false,
      });
    },
    ThrowStatement() {
      markHandled(open);
    },
    ReturnStatement(node) {
      if (
        isFailureReturn(node) ||
        isBooleanFailureReturn(node) ||
        recoversOnReturn(sourceCode, node)
      ) {
        markHandled(open);
      }
    },
    ExpressionStatement(node) {
      if (recovers(sourceCode, node)) {
        markHandled(open);
      }
    },
    CallExpression(node) {
      if (reportsFailure(node)) {
        markHandled(open);
      }
    },
    AssignmentExpression(node) {
      recordAssignment(open, node);
    },
    UpdateExpression(node) {
      recordAssignment(open, node);
    },
  };
}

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
    const open: Entry[] = [];
    return {
      ...scopeVisitors(open),
      ...handlingVisitors(open, sourceCode),
      'CatchClause:exit'(node) {
        const entry = open.pop();
        const used =
          onlyParsesText(node) ||
          fallsThroughToFailure(sourceCode, node) ||
          retriesUntilFlagFlips(sourceCode, node) ||
          isUsed(sourceCode, node, caughtReferences(sourceCode, node));
        if (isSilent(entry, used)) {
          context.report({ node, messageId: 'silent' });
        }
      },
    };
  },
};
