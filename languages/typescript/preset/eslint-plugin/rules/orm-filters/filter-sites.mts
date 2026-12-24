import type TypeScript from 'typescript';
import { descendantsOf, ts } from '../typed/typescript-views.mts';

const WRITE = 'write';
const RECORD = 'record';
const LIST = 'list';

export type Reach = typeof WRITE | typeof RECORD | typeof LIST;
export type Client = 'Prisma' | 'TypeORM';

export type FilterSite = {
  readonly call: TypeScript.CallExpression;
  readonly callee: TypeScript.PropertyAccessExpression;
  readonly method: string;
  readonly reach: Reach;
  readonly clients: readonly Client[];
  readonly filter: TypeScript.Expression;
};

type Method = {
  readonly reach: Reach;
  readonly clients: readonly Client[];
  readonly bare?: true;
};

const PRISMA: readonly Client[] = ['Prisma'];
const TYPEORM: readonly Client[] = ['TypeORM'];
const WHERE = 'where';
const METHODS: ReadonlyMap<string, Method> = new Map<string, Method>([
  ['deleteMany', { reach: WRITE, clients: PRISMA }],
  ['updateMany', { reach: WRITE, clients: PRISMA }],
  ['updateManyAndReturn', { reach: WRITE, clients: PRISMA }],
  ['findFirst', { reach: RECORD, clients: PRISMA }],
  ['findFirstOrThrow', { reach: RECORD, clients: PRISMA }],
  ['findMany', { reach: LIST, clients: PRISMA }],
  ['aggregate', { reach: LIST, clients: PRISMA }],
  ['groupBy', { reach: LIST, clients: PRISMA }],
  ['count', { reach: LIST, clients: ['Prisma', 'TypeORM'] }],
  ['findOne', { reach: RECORD, clients: TYPEORM }],
  ['findOneOrFail', { reach: RECORD, clients: TYPEORM }],
  ['findOneBy', { reach: RECORD, clients: TYPEORM, bare: true }],
  ['findOneByOrFail', { reach: RECORD, clients: TYPEORM, bare: true }],
  ['find', { reach: LIST, clients: TYPEORM }],
  ['findBy', { reach: LIST, clients: TYPEORM, bare: true }],
  ['findAndCount', { reach: LIST, clients: TYPEORM }],
  ['findAndCountBy', { reach: LIST, clients: TYPEORM, bare: true }],
  ['countBy', { reach: LIST, clients: TYPEORM, bare: true }],
]);

export function keyOf(name: TypeScript.PropertyName): string | undefined {
  return ts.isIdentifier(name) || ts.isStringLiteral(name) ? name.text : undefined;
}

function whereOf(options: TypeScript.ObjectLiteralExpression): TypeScript.Expression | undefined {
  for (const property of options.properties) {
    if (ts.isPropertyAssignment(property) && keyOf(property.name) === WHERE) {
      return property.initializer;
    }
    if (ts.isShorthandPropertyAssignment(property) && property.name.text === WHERE) {
      return property.name;
    }
  }
  return undefined;
}

function siteOf(node: TypeScript.Node): FilterSite | undefined {
  if (!(ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression))) {
    return undefined;
  }
  const callee = node.expression;
  const method = METHODS.get(callee.name.text);
  const argument = node.arguments.find((each) => ts.isObjectLiteralExpression(each));
  if (method === undefined || argument === undefined) {
    return undefined;
  }
  const { reach, clients, bare } = method;
  const filter = bare === true ? argument : whereOf(argument);
  return filter === undefined
    ? undefined
    : { call: node, callee, method: callee.name.text, reach, clients, filter };
}

export function filterSites(sourceFile: TypeScript.SourceFile): FilterSite[] {
  return descendantsOf(sourceFile)
    .map(siteOf)
    .filter((site) => site !== undefined);
}
