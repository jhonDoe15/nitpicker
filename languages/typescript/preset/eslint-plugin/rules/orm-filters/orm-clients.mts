import path from 'node:path';
import type TypeScript from 'typescript';
import { cachedValue } from '../../../../../../shared/values/caching/cached-value.mts';
import { packageVersion } from '../../../dependency-versions/library-behaviour.mts';
import { isAtLeast } from '../../fixes/queries/orm/project-files.mts';
import { packageOf } from '../contracts/infrastructure-types.mts';
import { hasStrictUndefined, prismaSchemasFor } from '../contracts/prisma-client.mts';
import type { ProgramScope } from '../program-rules/typed-program-rule.mts';
import { ts } from '../typed/typescript-views.mts';
import type { Client, FilterSite } from './filter-sites.mts';

const PRISMA_CLIENT = '@prisma/client';
const TYPEORM = 'typeorm';
const RAW_QUERY = '$queryRaw';
const WHERE_SETTING = 'invalidWhereValuesBehavior';
const DELEGATE = /^[a-z]/u;
const throwing = new WeakMap<TypeScript.Program, { readonly set: boolean }>();

function declarationFile(symbol: TypeScript.Symbol | undefined): string | undefined {
  return symbol?.declarations?.[0]?.getSourceFile().fileName;
}

function isAny(type: TypeScript.Type): boolean {
  return (type.flags & ts.TypeFlags.Any) !== 0;
}

function handlesInvalidValues(program: TypeScript.Program): boolean {
  return cachedValue(throwing, program, () => ({
    set: program
      .getSourceFiles()
      .some(
        (file) =>
          !(file.isDeclarationFile || file.fileName.includes('/node_modules/')) &&
          file.text.includes(WHERE_SETTING),
      ),
  })).set;
}

function dropsInTypeorm(file: string, { program }: ProgramScope): boolean {
  const version = packageVersion(file, TYPEORM);
  return (
    version !== undefined &&
    !isAtLeast(version, 1, 0) &&
    !path.basename(file).startsWith('Mongo') &&
    !handlesInvalidValues(program)
  );
}

function dropsInPrisma(
  { expression: client, name }: TypeScript.PropertyAccessExpression,
  file: string | undefined,
  scope: ProgramScope,
) {
  const type = scope.checker.getTypeAtLocation(client);
  const unresolved = isAny(type);
  const known =
    (unresolved && DELEGATE.test(name.text)) ||
    (file !== undefined && packageOf(file) === PRISMA_CLIENT) ||
    type.getProperty(RAW_QUERY) !== undefined;
  if (!known) {
    return false;
  }
  const schemas = prismaSchemasFor(scope.sourceFile.fileName, file);
  return !((unresolved && schemas.length === 0) || schemas.some(hasStrictUndefined));
}

export function droppingClient(site: FilterSite, scope: ProgramScope): Client | undefined {
  const file = declarationFile(scope.checker.getSymbolAtLocation(site.callee.name));
  if (file !== undefined && packageOf(file) === TYPEORM) {
    return site.clients.includes('TypeORM') && dropsInTypeorm(file, scope) ? 'TypeORM' : undefined;
  }
  const model = site.callee.expression;
  return site.clients.includes('Prisma') &&
    ts.isPropertyAccessExpression(model) &&
    dropsInPrisma(model, file, scope)
    ? 'Prisma'
    : undefined;
}
