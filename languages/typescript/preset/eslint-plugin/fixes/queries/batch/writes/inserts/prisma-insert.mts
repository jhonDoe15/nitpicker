import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { EXTENSIONS, hasNoMiddleware } from '../../lookups/prisma-lookup.mts';
import { isAtLeast } from '../../../orm/project-files.mts';
import { isScalarField, prismaSchema } from '../../../orm/prisma-schema.mts';
import { plainProperty, soleObjectArgument, valueOf } from '../../lookups/lookup-plan.mts';
import { spliced } from '../../text.mts';
import { isRowData } from './insert-data.mts';
import type { Insertion } from './insert-plan.mts';
import type { WriteSite } from '../write-loop.mts';

const CREATE_MANY_MAJOR = 4;

const PROVIDERS = new Set(['postgresql', 'mysql']);

function isScalarData(site: WriteSite, data: TSESTree.ObjectExpression): boolean {
  const { orm } = site;
  const schema = prismaSchema(orm.declarationFile);
  const fields = schema?.models.get(String(orm.model));
  if (schema === undefined || fields === undefined || data.properties.length === 0) {
    return false;
  }
  return data.properties.every((property) => {
    const field = plainProperty(property) ? fields.get(property.key.name) : undefined;
    return field !== undefined && isScalarField(schema, field);
  });
}

function mapped(site: WriteSite, data: TSESTree.ObjectExpression): string {
  return `(${site.loop.item.name}) => (${site.context.sourceCode.getText(data)})`;
}

type CreateData = {
  readonly data: TSESTree.ObjectExpression;
  readonly callee: TSESTree.MemberExpression;
};

function createData(call: TSESTree.CallExpression): CreateData | undefined {
  const found = soleObjectArgument(call);
  const data = found && valueOf(found.argument, 'data');
  return found?.argument.properties.length === 1 && data?.type === AST_NODE_TYPES.ObjectExpression
    ? { data, callee: found.callee }
    : undefined;
}

function supportsCreateMany({ orm, context }: WriteSite): boolean {
  const provider = prismaSchema(orm.declarationFile)?.provider;
  return (
    provider !== undefined &&
    PROVIDERS.has(provider) &&
    isAtLeast(orm.version, CREATE_MANY_MAJOR, 0) &&
    hasNoMiddleware(orm) &&
    !EXTENSIONS.test(context.sourceCode.text)
  );
}

export function prismaInsert(site: WriteSite): Insertion | undefined {
  const { call, orm, context } = site;
  const found = createData(call);
  if (
    orm.orm !== 'prisma' ||
    orm.method !== 'create' ||
    found === undefined ||
    !supportsCreateMany(site) ||
    !isScalarData(site, found.data) ||
    !isRowData(site, found.data)
  ) {
    return undefined;
  }
  const { data, callee } = found;
  return {
    callText: (part) =>
      spliced(context.sourceCode, call.range, [
        { range: callee.property.range, text: 'createMany' },
        { range: data.range, text: `${part}.map(${mapped(site, data)})` },
      ]),
  };
}
