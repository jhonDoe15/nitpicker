import { ok } from 'node:assert/strict';
import type { JSONSchema } from '@typescript-eslint/utils';
import { jsdocOptionSchema as untypedJsdocOptionSchema } from '../../../../../javascript/preset/documentation/jsdoc.mts';

export type JsdocProblem = { readonly messageId: string };

export type JsdocOptions = readonly [Readonly<Record<string, unknown>>?];

function isSchemaList(value: unknown): value is JSONSchema.JSONSchema4[] {
  return Array.isArray(value) && value.every((entry) => typeof entry === 'object');
}

function schemaList(value: unknown): JSONSchema.JSONSchema4[] {
  ok(isSchemaList(value), 'The JSDoc option schema is not a schema list.');
  return value;
}

export const jsdocOptionSchema = schemaList(untypedJsdocOptionSchema);
