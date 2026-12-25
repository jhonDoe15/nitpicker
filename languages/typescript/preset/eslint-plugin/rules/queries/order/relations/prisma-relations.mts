import {
  schemaIn,
  type PrismaField,
  type PrismaSchema,
} from '../../../../fixes/queries/orm/prisma-schema.mts';
import { prismaSchemasFor } from '../../../contracts/prisma-client.mts';

export type RelationKeys = {
  readonly fixed: readonly string[];
  readonly keys: readonly (readonly string[])[];
};
type Fields = ReadonlyMap<string, PrismaField>;
type Model = { readonly name: string; readonly fields: Fields; readonly schema: PrismaSchema };
type Listed = { readonly parent: string; readonly field: PrismaField };

const FIRST_LETTER = /^./u;

function modelNamed(schemas: readonly PrismaSchema[], name: string): Model | undefined {
  const models = schemas.flatMap((schema) => {
    const fields = schema.models.get(name);
    return fields === undefined ? [] : [{ name, fields, schema }];
  });
  return models[0];
}

function listedAt(
  schemas: readonly PrismaSchema[],
  delegate: string,
  path: readonly string[],
): Listed | undefined {
  let parent = delegate.replace(FIRST_LETTER, (letter) => letter.toUpperCase());
  let listed: Listed | undefined;
  for (const name of path) {
    parent = listed?.field.type ?? parent;
    const field = modelNamed(schemas, parent)?.fields.get(name);
    if (field === undefined) {
      return undefined;
    }
    listed = { parent, field };
  }
  return listed;
}

function keysOf({ name, fields, schema }: Model): (readonly string[])[] {
  const single = [...fields].filter(([, { id, unique }]) => id || unique);
  const joint = schema.uniqueKeys.filter(({ model }) => model === name);
  return [...single.map(([field]) => [field]), ...joint.map((key) => key.fields)];
}

function fixedFields({ fields }: Model, { parent, field }: Listed): readonly string[] {
  const back = [...fields.values()]
    .filter(({ type, relation }) => type === parent && relation.name === field.relation.name)
    .map(({ relation }) => relation.fields);
  return back.length === 1 ? back.flat() : [];
}

export function relationKeys(
  filename: string,
  delegate: string,
  path: readonly string[],
): RelationKeys | undefined {
  const schemas = prismaSchemasFor(filename, undefined)
    .map(schemaIn)
    .filter((schema) => schema !== undefined);
  const listed = listedAt(schemas, delegate, path);
  const model = listed && modelNamed(schemas, listed.field.type);
  return listed && model && { fixed: fixedFields(model, listed), keys: keysOf(model) };
}
