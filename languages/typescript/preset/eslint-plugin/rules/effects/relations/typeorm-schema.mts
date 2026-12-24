import type TypeScript from 'typescript';
import { packageFromPath } from '../../support/io/packages/packages.mts';
import { resolvedSymbol } from '../../support/io/implementations.mts';
import { cachedValue } from '../../../../../../../shared/values/caching/cached-value.mts';
import { ts } from '../../typed/typescript-views.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';

type RelationShape = {
  readonly many: boolean;
  readonly eagerMany: boolean;
  readonly siblings: ReadonlyMap<string, boolean>;
};
export type Relation = {
  readonly entity: string;
  readonly relation: string;
  readonly shape?: RelationShape;
};
type SchemaRelation = {
  readonly entity: string | undefined;
  readonly typeName: string | undefined;
  readonly relation: string;
};
export type Access = {
  readonly expression: TypeScript.Node;
  readonly name: { readonly text: string };
  readonly property: TypeScript.Symbol | undefined;
};

const RELATIONS = new Set(['ManyToOne', 'OneToMany', 'OneToOne', 'ManyToMany']);
const TO_MANY = new Set(['OneToMany', 'ManyToMany']);
const TYPEORM = 'typeorm';
const ENTITY_SCHEMA = 'EntitySchema';
const OPEN_TYPES = new Set<string | undefined>([undefined, 'ObjectLiteral', '__type']);
const schemaIndexes = new WeakMap<TypeScript.Program, SchemaRelation[]>();

export function typeormDeclaration(
  checker: TypeScript.TypeChecker,
  node: TypeScript.Node,
): TypeScript.Declaration | undefined {
  const declaration = resolvedSymbol(checker, node)?.declarations?.[0];
  const fromTypeorm =
    declaration !== undefined && packageFromPath(declaration.getSourceFile().fileName) === TYPEORM;
  return fromTypeorm ? declaration : undefined;
}

function isFromTypeorm(checker: TypeScript.TypeChecker, node: TypeScript.Node): boolean {
  return typeormDeclaration(checker, node) !== undefined;
}

function isTrueOption(argument: TypeScript.Node, option: string): boolean {
  return (
    ts.isObjectLiteralExpression(argument) &&
    argument.properties.some(
      (property) =>
        ts.isPropertyAssignment(property) &&
        property.name.getText() === option &&
        property.initializer.kind === ts.SyntaxKind.TrueKeyword,
    )
  );
}

function isLazyOption(argument: TypeScript.Node): boolean {
  return isTrueOption(argument, 'lazy');
}

function relationDecorator(
  checker: TypeScript.TypeChecker,
  declaration: TypeScript.PropertyDeclaration,
): TypeScript.CallExpression | undefined {
  return (ts.getDecorators(declaration) ?? [])
    .map(({ expression }) => expression)
    .find(
      (expression): expression is TypeScript.CallExpression =>
        ts.isCallExpression(expression) &&
        ts.isIdentifier(expression.expression) &&
        RELATIONS.has(expression.expression.text) &&
        isFromTypeorm(checker, expression.expression),
    );
}

function isPromiseTyped(declaration: TypeScript.PropertyDeclaration): boolean {
  const { type } = declaration;
  return (
    type !== undefined && ts.isTypeReferenceNode(type) && type.typeName.getText() === 'Promise'
  );
}

function propertyValue(
  object: TypeScript.ObjectLiteralExpression,
  name: string,
): TypeScript.Expression | undefined {
  const property = object.properties.find(
    (each): each is TypeScript.PropertyAssignment =>
      ts.isPropertyAssignment(each) && each.name.getText() === name,
  );
  return property?.initializer;
}

function schemaName(options: TypeScript.ObjectLiteralExpression): string | undefined {
  const name = propertyValue(options, 'name');
  return name !== undefined && ts.isStringLiteral(name) ? name.text : undefined;
}

function schemaOptions(
  checker: TypeScript.TypeChecker,
  node: TypeScript.NewExpression,
): TypeScript.ObjectLiteralExpression | undefined {
  const callee = ts.isPropertyAccessExpression(node.expression)
    ? node.expression.name
    : node.expression;
  const [options] = node.arguments ?? [];
  return ts.isIdentifier(callee) &&
    callee.text === ENTITY_SCHEMA &&
    options !== undefined &&
    ts.isObjectLiteralExpression(options) &&
    isFromTypeorm(checker, callee)
    ? options
    : undefined;
}

function lazyProperties(
  options: TypeScript.ObjectLiteralExpression,
): TypeScript.PropertyAssignment[] {
  const relations = propertyValue(options, 'relations');
  if (relations === undefined || !ts.isObjectLiteralExpression(relations)) {
    return [];
  }
  return relations.properties.filter(
    (each): each is TypeScript.PropertyAssignment =>
      ts.isPropertyAssignment(each) && isLazyOption(each.initializer),
  );
}

function schemaRelations(
  checker: TypeScript.TypeChecker,
  node: TypeScript.NewExpression,
): SchemaRelation[] {
  const options = schemaOptions(checker, node);
  if (options === undefined) {
    return [];
  }
  const typeName = node.typeArguments?.[0]?.getText();
  const entity = schemaName(options) ?? typeName;
  return lazyProperties(options).map((each) => ({
    entity,
    typeName,
    relation: each.name.getText(),
  }));
}

function schemaIndex(program: TypeScript.Program): SchemaRelation[] {
  return cachedValue(schemaIndexes, program, () => {
    const checker = program.getTypeChecker();
    const found: SchemaRelation[] = [];
    const pending: TypeScript.Node[] = program
      .getSourceFiles()
      .filter((file) => !file.isDeclarationFile && file.text.includes(ENTITY_SCHEMA));
    for (const node of pending) {
      if (ts.isNewExpression(node)) {
        appendAll(found, schemaRelations(checker, node));
      }
      ts.forEachChild(node, (child) => {
        pending.push(child);
      });
    }
    return found;
  });
}

function matchingSchema(
  program: TypeScript.Program,
  candidates: readonly SchemaRelation[],
  expression: TypeScript.Node,
): SchemaRelation | undefined {
  const type = program.getTypeChecker().getTypeAtLocation(expression);
  const typeName = (type.aliasSymbol ?? type.getSymbol())?.name;
  const open = (type.flags & ts.TypeFlags.Any) !== 0 || OPEN_TYPES.has(typeName);
  return (
    candidates.find((each) => each.typeName === typeName || each.entity === typeName) ??
    (open ? candidates[0] : undefined)
  );
}

function schemaRelation(program: TypeScript.Program, access: Access): Relation | undefined {
  const relation = access.name.text;
  const candidates = schemaIndex(program).filter((each) => each.relation === relation);
  if (candidates.length === 0) {
    return undefined;
  }
  const match = matchingSchema(program, candidates, access.expression);
  return match === undefined ? undefined : { entity: match.entity ?? 'entity', relation };
}

function isToMany(decorator: TypeScript.CallExpression): boolean {
  return ts.isIdentifier(decorator.expression) && TO_MANY.has(decorator.expression.text);
}

function relationShape(
  checker: TypeScript.TypeChecker,
  declaration: TypeScript.PropertyDeclaration,
  decorator: TypeScript.CallExpression,
): RelationShape {
  const siblings = new Map<string, boolean>();
  let eagerMany = false;
  for (const member of declaration.parent.members.filter(ts.isPropertyDeclaration)) {
    const found = relationDecorator(checker, member);
    if (found !== undefined) {
      siblings.set(member.name.getText(), isToMany(found));
      eagerMany ||= isToMany(found) && found.arguments.some((each) => isTrueOption(each, 'eager'));
    }
  }
  return { many: isToMany(decorator), eagerMany, siblings };
}

function isLazy(
  declaration: TypeScript.PropertyDeclaration,
  decorator: TypeScript.CallExpression,
): boolean {
  return decorator.arguments.some(isLazyOption) || isPromiseTyped(declaration);
}

function declaringEntity(declaration: TypeScript.PropertyDeclaration): string {
  return declaration.parent.name?.text ?? 'entity';
}

function decoratorRelation(checker: TypeScript.TypeChecker, access: Access): Relation | undefined {
  const declaration = access.property?.declarations?.find(ts.isPropertyDeclaration);
  const decorator = declaration === undefined ? undefined : relationDecorator(checker, declaration);
  if (declaration === undefined || decorator === undefined || !isLazy(declaration, decorator)) {
    return undefined;
  }
  return {
    entity: declaringEntity(declaration),
    relation: access.name.text,
    shape: relationShape(checker, declaration, decorator),
  };
}

export function decoratedRelation(
  program: TypeScript.Program,
  access: Access,
): Relation | undefined {
  return decoratorRelation(program.getTypeChecker(), access) ?? schemaRelation(program, access);
}

export function tsLazyRelation(
  program: TypeScript.Program,
  member: TypeScript.Node,
): Relation | undefined {
  if (!(ts.isPropertyAccessExpression(member) && ts.isIdentifier(member.name))) {
    return undefined;
  }
  const property = program.getTypeChecker().getSymbolAtLocation(member.name);
  return decoratedRelation(program, { expression: member.expression, name: member.name, property });
}
