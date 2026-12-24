import type TypeScript from 'typescript';
import { decoratorsOf } from '../../../rules/request-inputs/bindings/ts-nodes.mts';
import { packageFromPath } from '../../../rules/support/io/packages/packages.mts';
import { aliasedSymbolAt, isReference, ts } from '../../../rules/typed/typescript-views.mts';

export type KeyColumn = {
  readonly primary: boolean;
  readonly unique: boolean;
  readonly type: 'string' | 'number';
  readonly comparable: boolean;
};

type Checker = TypeScript.TypeChecker;
type Draft = {
  type: string | undefined;
  strategy: string | undefined;
  unique: boolean;
  primary: boolean;
  exact: boolean;
};

export const TYPEORM_PACKAGES: ReadonlySet<string> = new Set(['typeorm', '@n8n/typeorm']);

const GENERATED_COLUMN = 'PrimaryGeneratedColumn';
const INCREMENT = 'increment';
const STRING_TYPE = 'string';
const COLUMNS = new Set(['Column', 'PrimaryColumn', GENERATED_COLUMN]);
const RELATIONS = new Set([
  'ManyToOne',
  'OneToOne',
  'OneToMany',
  'ManyToMany',
  'TreeParent',
  'TreeChildren',
]);
const BANNED_OPTIONS = new Set([
  'transformer',
  'array',
  'collation',
  'enum',
  'generatedType',
  'asExpression',
  'srid',
  'spatialFeatureType',
  'hstoreType',
]);
const TEXT_TYPES = new Set(['varchar', 'character varying', 'text', 'string']);
const NUMBER_TYPES = new Set([
  'int',
  'integer',
  'int2',
  'int4',
  'smallint',
  'mediumint',
  'tinyint',
]);
const CASE_FOLDING_DRIVERS = ['mysql', 'mysql2', 'mariadb', 'mssql', 'tedious'];

function decoratorSymbol(
  checker: Checker,
  decorator: TypeScript.Decorator,
): TypeScript.Symbol | undefined {
  const call = decorator.expression;
  if (!ts.isCallExpression(call)) {
    return undefined;
  }
  const callee = ts.isPropertyAccessExpression(call.expression)
    ? call.expression.name
    : call.expression;
  return aliasedSymbolAt(checker, callee);
}

export function typeormName(checker: Checker, decorator: TypeScript.Decorator): string | undefined {
  const symbol = decoratorSymbol(checker, decorator);
  const file = symbol?.declarations?.[0]?.getSourceFile().fileName;
  const pkg = file === undefined ? undefined : packageFromPath(file);
  return pkg !== undefined && TYPEORM_PACKAGES.has(pkg) ? symbol?.name : undefined;
}

function textOf(node: TypeScript.Node): string | undefined {
  return ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)
    ? node.text
    : undefined;
}

function flagOf(node: TypeScript.Node): 'on' | 'off' | 'absent' {
  if (node.kind === ts.SyntaxKind.TrueKeyword) {
    return 'on';
  }
  return node.kind === ts.SyntaxKind.FalseKeyword ? 'off' : 'absent';
}

function applyOption(draft: Draft, name: string, value: TypeScript.Expression): boolean {
  if (BANNED_OPTIONS.has(name)) {
    draft.exact = false;
    return true;
  }
  if (name === 'type') {
    draft.type = textOf(value)?.toLowerCase();
    return draft.type !== undefined;
  }
  if (name === 'unique' || name === 'primary') {
    const flag = flagOf(value);
    draft[name] = flag === 'on';
    return flag !== 'absent';
  }
  if (name === 'generated') {
    draft.strategy = flagOf(value) === 'on' ? INCREMENT : textOf(value);
    return draft.strategy !== undefined;
  }
  return true;
}

function readObject(draft: Draft, object: TypeScript.ObjectLiteralExpression): boolean {
  return object.properties.every(
    (property) =>
      ts.isPropertyAssignment(property) &&
      (ts.isIdentifier(property.name) || ts.isStringLiteral(property.name)) &&
      applyOption(draft, property.name.text, property.initializer),
  );
}

function readArguments(
  draft: Draft,
  name: string,
  args: readonly TypeScript.Expression[],
): boolean {
  return args.every((argument) => {
    const text = textOf(argument);
    if (text !== undefined) {
      draft[name === GENERATED_COLUMN ? 'strategy' : 'type'] = text.toLowerCase();
      return true;
    }
    return ts.isObjectLiteralExpression(argument) && readObject(draft, argument);
  });
}

function soleColumn(
  checker: Checker,
  declaration: TypeScript.Node,
): { readonly decorator: TypeScript.Decorator; readonly name: string } | undefined {
  const found = decoratorsOf(declaration).flatMap((decorator) => {
    const name = typeormName(checker, decorator);
    return name !== undefined && COLUMNS.has(name) ? [{ decorator, name }] : [];
  });
  return found.length === 1 ? found[0] : undefined;
}

function staysExact(draft: Draft, name: string): boolean {
  if (name === GENERATED_COLUMN) {
    return draft.exact && (draft.strategy ?? INCREMENT) === INCREMENT;
  }
  return draft.exact && draft.strategy === undefined;
}

function columnDraft(checker: Checker, declaration: TypeScript.Node): Draft | undefined {
  const column = soleColumn(checker, declaration);
  if (column === undefined) {
    return undefined;
  }
  const { decorator, name } = column;
  const draft: Draft = {
    type: undefined,
    strategy: undefined,
    unique: false,
    primary: false,
    exact: true,
  };
  const call = decorator.expression;
  if (!(ts.isCallExpression(call) && readArguments(draft, name, call.arguments))) {
    return undefined;
  }
  draft.primary = draft.primary || name !== 'Column';
  draft.exact = staysExact(draft, name);
  return draft;
}

function uniqueByClass(
  checker: Checker,
  declaration: TypeScript.PropertyDeclaration,
  property: string,
): boolean {
  return decoratorsOf(declaration.parent)
    .flatMap(({ expression }) =>
      ts.isCallExpression(expression) ? [{ expression, decorator: expression.parent }] : [],
    )
    .filter(
      ({ decorator }) => ts.isDecorator(decorator) && typeormName(checker, decorator) === 'Unique',
    )
    .flatMap(({ expression }) => expression.arguments.filter(ts.isArrayLiteralExpression))
    .some(({ elements }) => elements.length === 1 && elements.every((e) => textOf(e) === property));
}

function scalarOf(type: TypeScript.Type): 'string' | 'number' | undefined {
  if ((type.flags & ts.TypeFlags.String) !== 0) {
    return STRING_TYPE;
  }
  return (type.flags & ts.TypeFlags.Number) !== 0 ? 'number' : undefined;
}

function propertyDeclarations(
  checker: Checker,
  entity: TypeScript.Type,
): { readonly name: string; readonly declaration: TypeScript.PropertyDeclaration }[] {
  return checker.getPropertiesOfType(entity).flatMap((symbol) => {
    const declaration = symbol.valueDeclaration;
    return declaration !== undefined && ts.isPropertyDeclaration(declaration)
      ? [{ name: symbol.name, declaration }]
      : [];
  });
}

function primaryNames(checker: Checker, entity: TypeScript.Type): string[] {
  return propertyDeclarations(checker, entity)
    .filter(({ declaration }) => columnDraft(checker, declaration)?.primary === true)
    .map(({ name }) => name);
}

export function primaryProperty(checker: Checker, entity: TypeScript.Type): string | undefined {
  const names = primaryNames(checker, entity);
  return names.length === 1 ? names[0] : undefined;
}

function foldsCase(dependencies: ReadonlySet<string>): boolean {
  return CASE_FOLDING_DRIVERS.some((name) => dependencies.has(name));
}

function isExactType(
  scalar: 'string' | 'number',
  dbType: string | undefined,
  dependencies: ReadonlySet<string>,
): boolean {
  const allowed = scalar === STRING_TYPE ? TEXT_TYPES : NUMBER_TYPES;
  const typeFits = dbType === undefined || allowed.has(dbType);
  return typeFits && !(scalar === STRING_TYPE && foldsCase(dependencies));
}

function declaredColumn(checker: Checker, entity: TypeScript.Type, property: string) {
  const symbol = checker.getPropertyOfType(entity, property);
  const declaration = symbol?.valueDeclaration;
  if (symbol === undefined || declaration === undefined || !ts.isPropertyDeclaration(declaration)) {
    return undefined;
  }
  const draft = columnDraft(checker, declaration);
  const type = scalarOf(checker.getTypeOfSymbolAtLocation(symbol, declaration));
  return draft === undefined || type === undefined ? undefined : { declaration, draft, type };
}

export function typeormKeyColumn(
  checker: Checker,
  entity: TypeScript.Type,
  {
    property,
    dependencies,
  }: { readonly property: string; readonly dependencies: ReadonlySet<string> },
): KeyColumn | undefined {
  const column = declaredColumn(checker, entity, property);
  if (column === undefined) {
    return undefined;
  }
  const { declaration, draft, type } = column;
  return {
    primary: draft.primary && primaryNames(checker, entity).length === 1,
    unique: draft.unique || uniqueByClass(checker, declaration, property),
    type,
    comparable: draft.exact && isExactType(type, draft.type, dependencies),
  };
}

function relatedTypes(checker: Checker, type: TypeScript.Type): TypeScript.Type[] {
  const members = type.isUnion() ? type.types : [type];
  return members.flatMap((member) => [
    member,
    ...(isReference(member) ? checker.getTypeArguments(member) : []),
  ]);
}

export function isSelfReferencing(checker: Checker, entity: TypeScript.Type): boolean {
  const own = entity.getSymbol();
  return propertyDeclarations(checker, entity).some(({ name, declaration }) => {
    const isRelation = decoratorsOf(declaration).some((decorator) =>
      RELATIONS.has(typeormName(checker, decorator) ?? ''),
    );
    const symbol = checker.getPropertyOfType(entity, name);
    return (
      isRelation &&
      symbol !== undefined &&
      relatedTypes(checker, checker.getTypeOfSymbolAtLocation(symbol, declaration)).some(
        (candidate) => candidate.getSymbol() === own,
      )
    );
  });
}
