import type TypeScript from 'typescript';
import { cachedValue } from '../../../../../shared/values/caching/cached-value.mts';

const SHAPE = {
  block: 'block',
  class: 'class',
  controlFlow: 'controlFlow',
  declareFunction: 'declareFunction',
  enum: 'enum',
  function: 'function',
  if: 'if',
  import: 'import',
  interface: 'interface',
  module: 'module',
  other: 'other',
  typeAlias: 'typeAlias',
  variable: 'variable',
} as const;

export type Shape = (typeof SHAPE)[keyof typeof SHAPE];

export type Boundary =
  'afterBlock' | 'afterImports' | 'controlFlow' | 'declaration' | 'multilineBinding';

export type Statement = {
  readonly shape: Shape;
  readonly name: string | undefined;
  readonly multiline: boolean;
};

const DECLARATIONS = new Set<Shape>([
  SHAPE.class,
  SHAPE.function,
  SHAPE.declareFunction,
  SHAPE.enum,
  SHAPE.interface,
  SHAPE.module,
  SHAPE.typeAlias,
  SHAPE.variable,
]);
const BLOCK_ENDED = new Set<Shape>([
  SHAPE.block,
  SHAPE.class,
  SHAPE.controlFlow,
  SHAPE.enum,
  SHAPE.function,
  SHAPE.if,
  SHAPE.interface,
  SHAPE.module,
]);
const FUNCTIONS = new Set<Shape>([SHAPE.function, SHAPE.declareFunction]);
const CONTROL_FLOW = new Set<Shape>([SHAPE.controlFlow, SHAPE.if]);
const COMPACT = new Set<Shape>([SHAPE.typeAlias, SHAPE.variable]);

type ShapeKinds = ReadonlyMap<TypeScript.SyntaxKind, Shape>;

const tables = new WeakMap<typeof TypeScript, ShapeKinds>();

function shapeKinds(ts: typeof TypeScript): ShapeKinds {
  const { SyntaxKind: kind } = ts;
  return new Map<TypeScript.SyntaxKind, Shape>([
    [kind.ClassDeclaration, SHAPE.class],
    [kind.EnumDeclaration, SHAPE.enum],
    [kind.InterfaceDeclaration, SHAPE.interface],
    [kind.ModuleDeclaration, SHAPE.module],
    [kind.TypeAliasDeclaration, SHAPE.typeAlias],
    [kind.VariableStatement, SHAPE.variable],
    [kind.ImportDeclaration, SHAPE.import],
    [kind.Block, SHAPE.block],
    [kind.IfStatement, SHAPE.if],
    [kind.DoStatement, SHAPE.controlFlow],
    [kind.ForInStatement, SHAPE.controlFlow],
    [kind.ForOfStatement, SHAPE.controlFlow],
    [kind.ForStatement, SHAPE.controlFlow],
    [kind.ReturnStatement, SHAPE.controlFlow],
    [kind.SwitchStatement, SHAPE.controlFlow],
    [kind.TryStatement, SHAPE.controlFlow],
    [kind.WhileStatement, SHAPE.controlFlow],
  ]);
}

export function shapeOf(ts: typeof TypeScript, node: TypeScript.Node): Shape {
  if (ts.isFunctionDeclaration(node)) {
    return node.body === undefined ? SHAPE.declareFunction : SHAPE.function;
  }
  return cachedValue(tables, ts, shapeKinds).get(node.kind) ?? SHAPE.other;
}

function isOverloadPair(previous: Statement, next: Statement): boolean {
  return (
    previous.shape === SHAPE.declareFunction &&
    previous.name !== undefined &&
    FUNCTIONS.has(next.shape) &&
    next.name === previous.name
  );
}

function isCompact({ shape, multiline }: Statement): boolean {
  return COMPACT.has(shape) && !multiline;
}

function declarationBoundary(
  previous: Statement,
  next: Statement,
  commented: boolean,
): Boundary | undefined {
  const pair = [previous, next];
  const bothCompact = pair.every(isCompact) && !commented;
  const declared = pair.some(({ shape }) => DECLARATIONS.has(shape));
  return declared && !bothCompact && !isOverloadPair(previous, next) ? 'declaration' : undefined;
}

function isImport({ shape }: Statement): boolean {
  return shape === SHAPE.import;
}

function topLevelBoundary(
  previous: Statement,
  next: Statement,
  commented: boolean,
): Boundary | undefined {
  if ([previous, next].some(isImport)) {
    return isImport(previous) && !isImport(next) ? 'afterImports' : undefined;
  }
  return declarationBoundary(previous, next, commented);
}

function isControlFlow({ shape }: Statement): boolean {
  return CONTROL_FLOW.has(shape);
}

function flowBoundary(previous: Statement, next: Statement): Boundary | undefined {
  const guard = previous.shape === SHAPE.if && !previous.multiline;
  if (isControlFlow(next) && !guard) {
    return 'controlFlow';
  }
  return BLOCK_ENDED.has(previous.shape) && previous.multiline ? 'afterBlock' : undefined;
}

function isBinding({ shape, multiline }: Statement): boolean {
  return shape === SHAPE.variable && multiline;
}

function nestedBoundary(previous: Statement, next: Statement): Boundary | undefined {
  if (isOverloadPair(previous, next)) {
    return undefined;
  }
  return [previous, next].some(isBinding) ? 'multilineBinding' : flowBoundary(previous, next);
}

export function boundaryBetween(
  previous: Statement,
  next: Statement,
  { topLevel, commented }: { readonly topLevel: boolean; readonly commented: boolean },
): Boundary | undefined {
  if (!topLevel) {
    return nestedBoundary(previous, next);
  }
  const top = topLevelBoundary(previous, next, commented);
  return top === undefined && !isImport(previous) ? nestedBoundary(previous, next) : top;
}
