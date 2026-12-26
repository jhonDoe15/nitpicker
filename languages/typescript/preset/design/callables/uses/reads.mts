import type TypeScript from 'typescript';
import { ts, chainEnd } from '../../syntax/typed.mts';
import {
  accessedName,
  declaredTypeOf,
  isAccess,
  isClosure,
  isPlainAssignment,
  lineOf,
  unwrap,
} from '../../syntax/nodes.mts';
import { entryOfNodeOrType } from '../../types/type-lookup.mts';
import { isValueDeclaration, symbolOf } from '../scope.mts';
import { isAskedCollaborator } from './collaborators.mts';
import { ownFieldOf } from './own-fields.mts';
import type { Fact, Scope } from '../../design-types.mts';

type Node = TypeScript.Node;
type Step = { child: Node; parent: Node | undefined };
type Value = { key: TypeScript.Symbol | string; declaration: Node | undefined };
type ReadValue = { type: string; fields: string[]; decided: string[]; line: number };
type Read = {
  key: TypeScript.Symbol | string;
  type: string;
  field: string;
  decided: boolean;
  line: number;
};

const VALUE_KINDS = new Set(['class', 'data']);
const LOGICAL = new Set([ts.SyntaxKind.AmpersandAmpersandToken, ts.SyntaxKind.BarBarToken]);

function logicalLeft(node: Node): Node | undefined {
  return ts.isBinaryExpression(node) && LOGICAL.has(node.operatorToken.kind)
    ? node.left
    : undefined;
}

function testedBy(node: Node): Node | undefined {
  if (
    ts.isIfStatement(node) ||
    ts.isWhileStatement(node) ||
    ts.isDoStatement(node) ||
    ts.isSwitchStatement(node)
  ) {
    return node.expression;
  }
  if (ts.isForStatement(node) || ts.isConditionalExpression(node)) {
    return node.condition;
  }
  return logicalLeft(node);
}

function isConditionOf(parent: Node, child: Node): boolean {
  return testedBy(parent) === child;
}

function isStatementNode(node: Node): boolean {
  return (
    ts.isBlock(node) ||
    (node.kind >= ts.SyntaxKind.FirstStatement && node.kind <= ts.SyntaxKind.LastStatement)
  );
}

function isActive({ child, parent }: Step): boolean {
  return parent !== undefined && !isClosure(parent) && isConditionOf(parent, child);
}

function climbs(step: Step): step is { child: Node; parent: Node } {
  const { child, parent } = step;
  return (
    parent !== undefined &&
    !isClosure(parent) &&
    !isStatementNode(parent) &&
    !isConditionOf(parent, child)
  );
}

function isDecided(access: Node): boolean {
  const start: Step = { child: access, parent: access.parent };
  const last = chainEnd(start, (step) =>
    climbs(step) ? { child: step.parent, parent: step.parent.parent } : undefined,
  );
  return isActive(last);
}

function localValue(scope: Scope, base: TypeScript.Identifier): Value | undefined {
  const symbol = symbolOf(scope, base);
  const declaration = symbol?.valueDeclaration;
  const inside = declaration !== undefined && declaration.getSourceFile() === scope.sourceFile;
  const local =
    symbol !== undefined &&
    inside &&
    isValueDeclaration(declaration) &&
    isInside(scope, declaration);
  return local ? { key: symbol, declaration } : undefined;
}

function valueOf(scope: Scope, base: Node): Value | undefined {
  if (ts.isIdentifier(base)) {
    return localValue(scope, base);
  }
  if (!ts.isPropertyAccessExpression(base)) {
    return undefined;
  }
  const field = ownFieldOf(scope, base);
  return field === undefined
    ? undefined
    : {
        key: `this.${field}`,
        declaration: scope.checker.getSymbolAtLocation(base.name)?.valueDeclaration,
      };
}

function isInside(scope: Scope, declaration: Node): boolean {
  const { node } = scope.site;
  return declaration.pos >= node.pos && declaration.end <= node.end;
}

function isMethod(scope: Scope, node: TypeScript.Node): boolean {
  const named = ts.isPropertyAccessExpression(node) ? node.name : node;
  const flags = scope.checker.getSymbolAtLocation(named)?.flags ?? 0;
  return (flags & ts.SymbolFlags.Method) !== 0;
}

function typedValue(scope: Scope, base: Node) {
  const value = valueOf(scope, base);
  if (value === undefined) {
    return undefined;
  }
  const entry = entryOfNodeOrType(scope, {
    typeNode: declaredTypeOf(value.declaration),
    type: scope.checker.getTypeAtLocation(base),
  });
  return entry !== undefined && VALUE_KINDS.has(entry.kind)
    ? { key: value.key, type: entry.id }
    : undefined;
}

function readOf(
  scope: Scope,
  node: TypeScript.PropertyAccessExpression | TypeScript.ElementAccessExpression,
): Read | undefined {
  const name = accessedName(node);
  if (name === undefined || !scope.registry.fieldNames.has(name)) {
    return undefined;
  }
  const base = unwrap(node.expression);
  if (base.kind === ts.SyntaxKind.ThisKeyword || isPlainAssignment(node)) {
    return undefined;
  }
  const value = typedValue(scope, base);
  return (
    value && {
      ...value,
      field: name,
      decided: isDecided(node) && !isMethod(scope, node) && !isAskedCollaborator(scope, node),
      line: lineOf(node),
    }
  );
}

export function readFacts(scope: Scope): Fact[] {
  const values = new Map<TypeScript.Symbol | string, ReadValue>();
  const reads = scope.nodes.filter(isAccess).map((node) => readOf(scope, node));
  for (const read of reads.filter((found) => found !== undefined)) {
    const known = values.get(read.key) ?? {
      type: read.type,
      fields: [],
      decided: [],
      line: read.line,
    };
    if (!known.fields.includes(read.field)) {
      known.fields.push(read.field);
    }
    if (read.decided && !known.decided.includes(read.field)) {
      known.decided.push(read.field);
    }
    values.set(read.key, known);
  }
  return [...values.values()].map(({ decided, ...rest }) => ({
    ...rest,
    ...(decided.length === 0 ? {} : { decided }),
  }));
}
