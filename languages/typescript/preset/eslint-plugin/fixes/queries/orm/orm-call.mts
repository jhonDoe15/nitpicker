import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { typeServices, type Context } from '../../../rules/security/security-values.mts';
import { calleeDeclaration } from '../../../rules/support/io/implementations.mts';
import { declaringPackage } from '../../../rules/support/io/packages/declaring-package.mts';
import { declarationsOf, isReference, ts } from '../../../rules/typed/typescript-views.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { packageVersion } from '../../../../dependency-versions/library-behaviour.mts';
import { TYPEORM_PACKAGES } from './typeorm-columns.mts';

const IOREDIS = 'ioredis';

type Services = NonNullable<ReturnType<typeof typeServices>>;

type Orm = 'typeorm' | 'prisma' | typeof IOREDIS | 'node-redis';

export type OrmCall = {
  readonly orm: Orm;
  readonly pkg: string;
  readonly version: string | undefined;
  readonly method: string;
  readonly receiver: TSESTree.Expression;
  readonly entity: TypeScript.Type | undefined;
  readonly model: string | undefined;
  readonly declarationFile: string;
};

type Declared = { readonly file: string; readonly pkg: string; readonly owner: string | undefined };

const PRISMA_PACKAGES = new Set(['.prisma/client', '@prisma/client']);
const REDIS_PACKAGES = new Set(['@redis/client', 'redis']);
const NODE_REDIS_COMMANDS = /\/client\/commands\.d\.ts$/u;
const MAX_BASES = 12;

function ownerOf(declaration: TypeScript.Declaration): string | undefined {
  const container = declaration.parent;
  const named = ts.isClassLike(container) || ts.isInterfaceDeclaration(container);
  return named ? container.name?.text : undefined;
}

function declaredPackage(type: TypeScript.Type): string | undefined {
  const [declaration] = declarationsOf(type.getSymbol());
  return declaration && declaringPackage(declaration.getSourceFile());
}

function isTypeormRepository(type: TypeScript.Type): boolean {
  const pkg = declaredPackage(type);
  return type.getSymbol()?.name === 'Repository' && pkg !== undefined && TYPEORM_PACKAGES.has(pkg);
}

function repositoryEntity(
  checker: TypeScript.TypeChecker,
  start: TypeScript.Type,
): TypeScript.Type | undefined {
  const pending = [checker.getNonNullableType(start)];
  for (const type of pending) {
    if (isTypeormRepository(type)) {
      return isReference(type) ? checker.getTypeArguments(type)[0] : undefined;
    }
    if (pending.length < MAX_BASES && type.isClassOrInterface()) {
      appendAll(pending, checker.getBaseTypes(type));
    }
  }
  return undefined;
}

function isNamedClient(
  type: TypeScript.Type,
  name: string,
  packages: ReadonlySet<string>,
): boolean {
  const pkg = declaredPackage(type);
  return type.getSymbol()?.name === name && pkg !== undefined && packages.has(pkg);
}

type Site = {
  readonly services: Services;
  readonly declared: Declared;
  readonly method: string;
};

function declaredOf(context: Context, call: TSESTree.CallExpression): Site | undefined {
  const services = typeServices(context);
  const tsCall = services?.esTreeNodeToTSNodeMap.get(call);
  if (
    services === undefined ||
    tsCall === undefined ||
    !ts.isCallExpression(tsCall) ||
    !ts.isPropertyAccessExpression(tsCall.expression)
  ) {
    return undefined;
  }
  const { name } = tsCall.expression;
  const declaration = calleeDeclaration(services.program.getTypeChecker(), name);
  if (declaration === undefined) {
    return undefined;
  }
  const source = declaration.getSourceFile();
  const pkg = declaringPackage(source);
  return pkg === undefined
    ? undefined
    : {
        services,
        declared: { file: source.fileName, pkg, owner: ownerOf(declaration) },
        method: name.text,
      };
}

type Found = Pick<OrmCall, 'orm' | 'entity' | 'model'>;

function typeormFound(services: Services, receiver: TSESTree.Expression): Found | undefined {
  const entity = repositoryEntity(
    services.program.getTypeChecker(),
    services.getTypeAtLocation(receiver),
  );
  return entity === undefined ? undefined : { orm: 'typeorm', entity, model: undefined };
}

function prismaFound(
  services: Services,
  receiver: TSESTree.Expression,
  owner: string,
): Found | undefined {
  if (receiver.type !== AST_NODE_TYPES.MemberExpression || receiver.computed) {
    return undefined;
  }
  const client = services.getTypeAtLocation(receiver.object);
  const plain = isNamedClient(client, 'PrismaClient', PRISMA_PACKAGES);
  return plain
    ? { orm: 'prisma', entity: undefined, model: owner.slice(0, -'Delegate'.length) }
    : undefined;
}

function redisFound(services: Services, receiver: TSESTree.Expression): Found | undefined {
  const type = services.program
    .getTypeChecker()
    .getNonNullableType(services.getTypeAtLocation(receiver));
  const plain = isNamedClient(type, 'Redis', new Set([IOREDIS]));
  return plain ? { orm: IOREDIS, entity: undefined, model: undefined } : undefined;
}

function commandFound({ file, pkg }: Declared): Found | undefined {
  const isClientCommand =
    REDIS_PACKAGES.has(pkg) && NODE_REDIS_COMMANDS.test(file.replaceAll('\\', '/'));
  return isClientCommand ? { orm: 'node-redis', entity: undefined, model: undefined } : undefined;
}

function foundOf(
  services: Services,
  receiver: TSESTree.Expression,
  declared: Declared,
): Found | undefined {
  const { pkg, owner } = declared;
  if (TYPEORM_PACKAGES.has(pkg) && owner === 'Repository') {
    return typeormFound(services, receiver);
  }
  if (PRISMA_PACKAGES.has(pkg) && owner?.endsWith('Delegate') === true) {
    return prismaFound(services, receiver, owner);
  }
  return pkg === IOREDIS ? redisFound(services, receiver) : commandFound(declared);
}

export function ormCall(context: Context, call: TSESTree.CallExpression): OrmCall | undefined {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return undefined;
  }
  const site = declaredOf(context, call);
  const found =
    site === undefined ? undefined : foundOf(site.services, callee.object, site.declared);
  if (site === undefined || found === undefined) {
    return undefined;
  }
  const { file, pkg } = site.declared;
  return {
    ...found,
    pkg,
    method: site.method,
    receiver: callee.object,
    declarationFile: file,
    version: packageVersion(file, found.orm === 'prisma' ? '@prisma/client' : pkg),
  };
}
