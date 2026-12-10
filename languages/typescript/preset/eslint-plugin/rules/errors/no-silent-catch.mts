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

const BOUNDARY = 'boundary';

type Entry = Handling | typeof BOUNDARY;

function enclosingHandlings(open: readonly Entry[], node: TSESTree.Node): Handling[] {
  const inside: Handling[] = [];
  for (const entry of open.toReversed()) {
    if (entry === BOUNDARY) {
      return inside;
    }
    if (inCatchScope(node, entry.handler)) {
      inside.push(entry);
    }
  }
  return inside;
}

function markHandled(open: readonly Entry[], node: TSESTree.Node): void {
  for (const entry of enclosingHandlings(open, node)) {
    entry.handled = true;
  }
}

function recordAssignment(open: readonly Entry[], node: Assignment): void {
  for (const entry of enclosingHandlings(open, node)) {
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
      declare(open, patternNames(node.id ?? undefined));
    },
  };
}

function handlingVisitors(open: Entry[]): TSESLint.RuleListener {
  return {
    CatchClause(node) {
      open.push({
        handler: node,
        declared: new Set(patternNames(node.param ?? undefined)),
        assignments: [],
        handled: false,
      });
    },
    ThrowStatement(node) {
      markHandled(open, node);
    },
    ReturnStatement(node) {
      if (isFailureReturn(node)) {
        markHandled(open, node);
      }
    },
    CallExpression(node) {
      if (isErrorResponse(node) || passesNewError(node)) {
        markHandled(open, node);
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
      ...handlingVisitors(open),
      'CatchClause:exit'(node) {
        const entry = open.pop();
        const used = caughtReferences(sourceCode, node).some((reference) => isUse(reference, node));
        if (isSilent(entry, used)) {
          context.report({ node, messageId: 'silent' });
        }
      },
    };
  },
};
