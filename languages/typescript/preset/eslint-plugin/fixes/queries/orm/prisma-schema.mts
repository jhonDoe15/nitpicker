import path from 'node:path';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import type { StampedCache } from '../../../rules/contracts/prisma-client.mts';
import { readStamped } from '../../../../modules/stamped-file-cache.mts';
import { readFileText } from '../../support/project/read-file.mts';

type PrismaRelation = {
  readonly name: string | undefined;
  readonly fields: readonly string[];
};

export type PrismaField = {
  readonly type: string;
  readonly optional: boolean;
  readonly list: boolean;
  readonly id: boolean;
  readonly unique: boolean;
  readonly native: string | undefined;
  readonly relation: PrismaRelation;
};

type PrismaUniqueKey = { readonly model: string; readonly fields: readonly string[] };

export type PrismaSchema = {
  readonly provider: string | undefined;
  readonly models: ReadonlyMap<string, ReadonlyMap<string, PrismaField>>;
  readonly uniqueKeys: readonly PrismaUniqueKey[];
  readonly enums: ReadonlySet<string>;
};

export type PrismaKey = {
  readonly primary: boolean;
  readonly unique: boolean;
  readonly type: 'string' | 'number';
  readonly comparable: boolean;
};

const schemas: StampedCache<PrismaSchema | undefined> = new Map();
const BLOCK = /^(model|enum|datasource|view|type)\s+(\w+)\s*\{([\s\S]*?)^\}/gmu;
const FIELD = /^\s*(\w+)\s+(\w+)(\?|\[\])?((?:[^\w\n\r\u2028\u2029].*)?)$/u;
const PROVIDER = /provider\s*=\s*"([^"]+)"/u;
const UNIQUE_KEY =
  /^\s*@@(?:id|unique)\s*\((?:[^[\]\n]*\bfields\s*:)?\s*\[(?<fields>[^\]]*)\].*$/gmu;
const PARTIAL_KEY = /\bwhere\s*:/u;
const UNIQUE_FIELD = /(?<!@)@unique\b(?!\([^)]*\bwhere\s*:)/u;
const RELATION_NAME = /@relation\s*\((?:[^)]*\bname\s*:)?\s*"(?<name>[^"]*)"/u;
const RELATION_FIELDS = /\bfields\s*:\s*\[(?<fields>[^\]]*)\]/u;
const FIELD_OPTIONS = /\([^)]*\)/gu;
const NATIVE = /@db\.(\w+)/u;
const SCALARS = new Set([
  'String',
  'Int',
  'BigInt',
  'Float',
  'Decimal',
  'Boolean',
  'DateTime',
  'Json',
  'Bytes',
]);
const STRING_KEY = 'string';
const KEY_TYPES = new Map<string, 'string' | 'number'>([
  ['String', STRING_KEY],
  ['Int', 'number'],
]);
const EXACT_PROVIDERS = new Set(['postgresql', 'cockroachdb', 'sqlite', 'mysql', 'sqlserver']);
const CASE_FOLDING_PROVIDERS = new Set(['mysql', 'sqlserver']);
const TEXT_NATIVES = new Set(['VarChar', 'Text']);
const NUMBER_NATIVES = new Set(['Int', 'Integer', 'SmallInt']);

function stripComment(line: string): string {
  const index = line.indexOf('//');
  const quotes = index === -1 ? 0 : line.slice(0, index).split('"').length - 1;
  return index !== -1 && quotes % 2 === 0 ? line.slice(0, index) : line;
}

function fieldNames(list = ''): string[] {
  return list
    .replaceAll(FIELD_OPTIONS, '')
    .split(',')
    .map((name) => name.trim())
    .filter((name) => name !== '');
}

function relationOf(attributes: string): PrismaRelation {
  return {
    name: RELATION_NAME.exec(attributes)?.groups?.['name'],
    fields: fieldNames(RELATION_FIELDS.exec(attributes)?.groups?.['fields']),
  };
}

function fieldOf(line: string): [string, PrismaField] | undefined {
  const match = FIELD.exec(line);
  const [, name, type, suffix = '', attributes = ''] = match ?? [];
  if (name === undefined || type === undefined || line.trimStart().startsWith('@@')) {
    return undefined;
  }
  return [
    name,
    {
      type,
      optional: suffix === '?',
      list: suffix === '[]',
      id: /(?<!@)@id\b/u.test(attributes),
      unique: UNIQUE_FIELD.test(attributes),
      native: NATIVE.exec(attributes)?.[1],
      relation: relationOf(attributes),
    },
  ];
}

function uniqueKeysIn(model: string, body: string): PrismaUniqueKey[] {
  return [...body.matchAll(UNIQUE_KEY)]
    .filter(([key]) => !PARTIAL_KEY.test(key))
    .map(({ groups }) => ({ model, fields: fieldNames(groups?.['fields']) }));
}

function schemaText(file: string): string | undefined {
  const read = readFileText(file);
  return read.kind === 'unreadable'
    ? undefined
    : read.text.split('\n').map(stripComment).join('\n');
}

function parseSchema(file: string): PrismaSchema | undefined {
  const text = schemaText(file);
  if (text === undefined) {
    return undefined;
  }
  const models = new Map<string, ReadonlyMap<string, PrismaField>>();
  const uniqueKeys: PrismaUniqueKey[] = [];
  const enums = new Set<string>();
  let provider: string | undefined;
  for (const [, kind, name = '', body = ''] of text.matchAll(BLOCK)) {
    if (kind === 'enum') {
      enums.add(name);
    } else if (kind === 'datasource') {
      provider = PROVIDER.exec(body)?.[1];
    } else {
      appendAll(uniqueKeys, uniqueKeysIn(name, body));
      models.set(
        name,
        new Map(
          body
            .split('\n')
            .map(fieldOf)
            .filter((entry) => entry !== undefined),
        ),
      );
    }
  }
  return { provider, models, uniqueKeys, enums };
}

export function schemaIn(file: string): PrismaSchema | undefined {
  return readStamped(schemas, file, parseSchema);
}

export function prismaSchema(declarationFile: string): PrismaSchema | undefined {
  return schemaIn(path.join(path.dirname(declarationFile), 'schema.prisma'));
}

export function isScalarField(schema: PrismaSchema, field: PrismaField): boolean {
  return !field.list && (SCALARS.has(field.type) || schema.enums.has(field.type));
}

function keyType(field: PrismaField): 'string' | 'number' | undefined {
  return field.optional || field.list ? undefined : KEY_TYPES.get(field.type);
}

function comparesExactly(
  provider: string | undefined,
  type: 'string' | 'number',
  native: string | undefined,
): boolean {
  const natives = type === STRING_KEY ? TEXT_NATIVES : NUMBER_NATIVES;
  return (
    provider !== undefined &&
    EXACT_PROVIDERS.has(provider) &&
    (native === undefined || natives.has(native)) &&
    !(type === STRING_KEY && CASE_FOLDING_PROVIDERS.has(provider))
  );
}

export function prismaKey(
  schema: PrismaSchema,
  model: string,
  property: string,
): PrismaKey | undefined {
  const field = schema.models.get(model)?.get(property);
  if (field === undefined) {
    return undefined;
  }
  const type = keyType(field);
  if (type === undefined) {
    return undefined;
  }
  const comparable = comparesExactly(schema.provider, type, field.native);
  return { primary: field.id, unique: field.unique, type, comparable };
}
