import type TypeScript from 'typescript';

export type Shape =
  | 'block'
  | 'class'
  | 'controlFlow'
  | 'declareFunction'
  | 'enum'
  | 'function'
  | 'if'
  | 'import'
  | 'interface'
  | 'module'
  | 'other'
  | 'typeAlias'
  | 'variable';

export type Boundary =
  'afterBlock' | 'afterImports' | 'controlFlow' | 'declaration' | 'multilineBinding';

export type Statement = {
  readonly shape: Shape;
  readonly name: string | undefined;
  readonly multiline: boolean;
};

const DECLARATIONS = new Set<Shape>([
  'class',
  'function',
  'declareFunction',
  'enum',
  'interface',
  'module',
  'typeAlias',
  'variable',
]);
const BLOCK_ENDED = new Set<Shape>([
  'block',
  'class',
  'controlFlow',
  'enum',
  'function',
  'if',
  'interface',
  'module',
]);
const COMPACT = new Set<Shape>(['typeAlias', 'variable']);

type ShapeKinds = ReadonlyMap<TypeScript.SyntaxKind, Shape>;

const tables = new WeakMap<typeof TypeScript, ShapeKinds>();

function shapeKinds(ts: typeof TypeScript): ShapeKinds {
  const { SyntaxKind: kind } = ts;
  return new Map<TypeScript.SyntaxKind, Shape>([
    [kind.ClassDeclaration, 'class'],
    [kind.EnumDeclaration, 'enum'],
    [kind.InterfaceDeclaration, 'interface'],
    [kind.ModuleDeclaration, 'module'],
    [kind.TypeAliasDeclaration, 'typeAlias'],
    [kind.VariableStatement, 'variable'],
    [kind.ImportDeclaration, 'import'],
    [kind.Block, 'block'],
    [kind.IfStatement, 'if'],
    [kind.DoStatement, 'controlFlow'],
    [kind.ForInStatement, 'controlFlow'],
    [kind.ForOfStatement, 'controlFlow'],
    [kind.ForStatement, 'controlFlow'],
    [kind.ReturnStatement, 'controlFlow'],
    [kind.SwitchStatement, 'controlFlow'],
    [kind.TryStatement, 'controlFlow'],
    [kind.WhileStatement, 'controlFlow'],
  ]);
}

export function shapeOf(ts: typeof TypeScript, node: TypeScript.Node): Shape {
  if (ts.isFunctionDeclaration(node)) {
    return node.body === undefined ? 'declareFunction' : 'function';
  }
  const known = tables.get(ts) ?? shapeKinds(ts);
  tables.set(ts, known);
  return known.get(node.kind) ?? 'other';
}

function isOverloadPair(previous: Statement, next: Statement): boolean {
  return (
    previous.shape === 'declareFunction' &&
    previous.name !== undefined &&
    (next.shape === 'function' || next.shape === 'declareFunction') &&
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
  const declared = DECLARATIONS.has(previous.shape) || DECLARATIONS.has(next.shape);
  const compact = isCompact(previous) && isCompact(next) && !commented;
  return declared && !compact && !isOverloadPair(previous, next) ? 'declaration' : undefined;
}

function topLevelBoundary(
  previous: Statement,
  next: Statement,
  commented: boolean,
): Boundary | undefined {
  if (previous.shape === 'import' || next.shape === 'import') {
    return previous.shape === 'import' && next.shape !== 'import' ? 'afterImports' : undefined;
  }
  return declarationBoundary(previous, next, commented);
}

function isControlFlow({ shape }: Statement): boolean {
  return shape === 'controlFlow' || shape === 'if';
}

function flowBoundary(previous: Statement, next: Statement): Boundary | undefined {
  const guard = previous.shape === 'if' && !previous.multiline;
  if (isControlFlow(next) && !guard) {
    return 'controlFlow';
  }
  return BLOCK_ENDED.has(previous.shape) && previous.multiline ? 'afterBlock' : undefined;
}

function nestedBoundary(previous: Statement, next: Statement): Boundary | undefined {
  if (isOverloadPair(previous, next)) {
    return undefined;
  }
  const binding = (statement: Statement): boolean =>
    statement.shape === 'variable' && statement.multiline;
  return binding(previous) || binding(next) ? 'multilineBinding' : flowBoundary(previous, next);
}

export function boundaryBetween(
  previous: Statement,
  next: Statement,
  { topLevel, commented }: { readonly topLevel: boolean; readonly commented: boolean },
): Boundary | undefined {
  const top = topLevel ? topLevelBoundary(previous, next, commented) : undefined;
  if (top !== undefined || (topLevel && previous.shape === 'import')) {
    return top;
  }
  return nestedBoundary(previous, next);
}
