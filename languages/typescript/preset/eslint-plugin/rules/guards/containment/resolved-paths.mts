import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { importedCalleeName } from '../../analysis/subprocess-calls.mts';
import {
  INSIDE,
  OUTSIDE,
  checkOperands,
  proves,
  type Check,
  type ContainmentScope,
} from './containment-tests.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { expandsFully } from '../../../../../../../shared/traversal.mts';
import { exitsWhenOutside, statementsIn } from './checked-statements.mts';
import { boundOnce } from './resolved-bindings.mts';

type Node = TSESTree.Node;

const REALPATHS = new Set(['realpath', 'realpathSync']);

function realpathName(scope: ContainmentScope, call: TSESTree.CallExpression): string | undefined {
  const name = importedCalleeName(call.callee, scope.fs) ?? '';
  const awaited = call.parent.type === AST_NODE_TYPES.AwaitExpression;
  const resolves = REALPATHS.has(name) && call.arguments.length === 1;
  return resolves && (awaited || name.endsWith('Sync')) ? name : undefined;
}

function operandParts(value: Node): Node[] | undefined {
  if (value.type === AST_NODE_TYPES.Identifier || value.type === AST_NODE_TYPES.Literal) {
    return [];
  }
  if (value.type === AST_NODE_TYPES.AwaitExpression) {
    return [value.argument];
  }
  if (value.type === AST_NODE_TYPES.MemberExpression) {
    return value.computed ? undefined : [value.object];
  }
  return value.type === AST_NODE_TYPES.BinaryExpression && value.operator === '+'
    ? [value.left, value.right]
    : undefined;
}

function derivedParts(scope: ContainmentScope, call: TSESTree.CallExpression): Node[] | undefined {
  const derives =
    realpathName(scope, call) !== undefined ||
    importedCalleeName(call.callee, scope.pathModule) !== undefined;
  return derives ? call.arguments : undefined;
}

function pureParts(scope: ContainmentScope, value: Node): Node[] | undefined {
  return value.type === AST_NODE_TYPES.CallExpression
    ? derivedParts(scope, value)
    : operandParts(value);
}

function isPureValue(scope: ContainmentScope, node: Node): boolean {
  return expandsFully(node, (value) => pureParts(scope, value));
}

function onlyDerivesPaths(
  scope: ContainmentScope,
  statement: Node,
): statement is TSESTree.VariableDeclaration {
  return (
    statement.type === AST_NODE_TYPES.VariableDeclaration &&
    statement.declarations.every(
      ({ id, init }) =>
        id.type === AST_NODE_TYPES.Identifier && init !== null && isPureValue(scope, init),
    )
  );
}

function within(node: Node, outer: Node): boolean {
  return node.range[0] >= outer.range[0] && node.range[1] <= outer.range[1];
}

function isHandedOn(identifier: Node): boolean {
  const { parent } = identifier;
  return (
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments.some((argument) => argument === identifier)
  );
}

function usesEarly(check: Check, test: Node, wanted: typeof INSIDE | typeof OUTSIDE): boolean {
  const operands = checkOperands(check, test, wanted);
  const lastCheck = operands.findLastIndex(({ checks }) => checks);
  const early = operands.slice(0, lastCheck).filter(({ checks }) => !checks);
  return check.variable.references.some(({ identifier }) =>
    early.some(({ node }) => within(identifier, node)),
  );
}

function usesBeforeKnownInside(check: Check, guard: Node): boolean {
  return (
    guard.type === AST_NODE_TYPES.IfStatement &&
    (usesEarly(check, guard.test, OUTSIDE) ||
      check.variable.references.some(
        ({ identifier }) => within(identifier, guard.consequent) && isHandedOn(identifier),
      ))
  );
}

function derivedFrom(
  scope: ContainmentScope,
  variable: TSESLint.Scope.Variable,
  declarations: readonly TSESTree.VariableDeclaration[],
): TSESLint.Scope.Variable[] {
  const derived = [variable];
  for (const declarator of declarations.flatMap(({ declarations: each }) => each)) {
    const reads = derived.some(({ references }) =>
      references.some(({ identifier }) => within(identifier, declarator)),
    );
    if (reads) {
      appendAll(derived, [...scope.sourceCode.getDeclaredVariables(declarator)]);
    }
  }
  return derived;
}

type ResolvedPath = {
  readonly resolved: Node;
  readonly derived: readonly TSESLint.Scope.Variable[];
};

function usedOnlyInside(check: Check, guard: Node, { resolved, derived }: ResolvedPath): boolean {
  if (
    guard.type !== AST_NODE_TYPES.IfStatement ||
    !proves(check, guard.test, INSIDE) ||
    usesEarly(check, guard.test, INSIDE)
  ) {
    return false;
  }
  const { test, consequent } = guard;
  const elsewhere = derived
    .flatMap(({ references }) => references)
    .filter(
      ({ identifier: { range } }) => range[0] >= test.range[1] || range[0] < resolved.range[0],
    );
  return elsewhere.every(({ identifier }) => within(identifier, consequent));
}

function isCheckedNext(check: Check, resolved: Node, statements: readonly Node[]): boolean {
  const later = statements.slice(statements.indexOf(resolved) + 1);
  const at = later.findIndex((statement) => !onlyDerivesPaths(check, statement));
  const guard = later[at];
  if (guard === undefined) {
    return false;
  }
  if (exitsWhenOutside(check, guard)) {
    return !usesBeforeKnownInside(check, guard);
  }
  const derived = derivedFrom(
    check,
    check.variable,
    later.slice(0, at).filter((statement) => onlyDerivesPaths(check, statement)),
  );
  return usedOnlyInside(check, guard, { resolved, derived });
}

export function isCheckedOnceResolved(
  scope: ContainmentScope,
  sink: TSESTree.CallExpression,
  argument: Node,
): boolean {
  if (realpathName(scope, sink) === undefined || sink.arguments[0] !== argument) {
    return false;
  }
  const bound = boundOnce(scope, sink);
  const statements = bound && statementsIn(bound.statement.parent);
  return (
    bound !== undefined &&
    statements !== undefined &&
    isCheckedNext({ ...scope, variable: bound.variable }, bound.statement, statements)
  );
}
