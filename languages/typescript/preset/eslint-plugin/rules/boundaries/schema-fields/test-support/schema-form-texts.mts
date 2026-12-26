type SchemaFormText = { readonly example: string; readonly allowed?: string };

export const SCHEMA_FORM_TEXTS = {
  zod: {
    example: 'z.string().trim().min(1) or z.email()',
    allowed: 'z.object({...}), which drops unknown keys, or z.strictObject({...}) to reject them',
  },
  valibot: {
    example: 'v.pipe(v.string(), v.trim(), v.minLength(1)) or v.pipe(v.string(), v.email())',
    allowed: 'v.object({...}), which drops unknown keys, or v.strictObject({...}) to reject them',
  },
  yup: { example: 'yup.string().trim().required() or mixed().oneOf([...]) or mixed().test(...)' },
  joi: {
    example: 'Joi.string().trim().min(1) or Joi.any().valid(...) or Joi.any().custom(...)',
    allowed: 'Joi.object({...}) as it is, which rejects unknown keys, or name the extra keys',
  },
  'io-ts': { example: 't.string with a refinement or a branded codec' },
  arktype: { example: '"string > 0" or "string.email"' },
  ajv: {
    example: "{ type: 'string', minLength: 1 } or { type: 'string', format: 'email' }",
    allowed:
      'additionalProperties: false, which rejects unknown keys (removeAdditional on the Ajv instance drops them instead)',
  },
  typebox: {
    example: "Type.String({ minLength: 1 }) or Type.String({ format: 'email' })",
    allowed:
      'Type.Object({...}) without additionalProperties, which Value.Parse cleans of unknown keys, or additionalProperties: false to reject them',
  },
  superstruct: { example: 'nonempty(string()) or refine(string(), ...)' },
  runtypes: { example: 'String.withConstraint(...) or a literal union' },
  effect: {
    example: 'Schema.NonEmptyTrimmedString or Schema.String.pipe(Schema.pattern(...))',
    allowed:
      'Schema.Struct({...}) without the index signature, which drops unknown keys on decode, or a Record whose value schema validates',
  },
  valita: {
    example: 'v.string().assert((value) => value.length > 0)',
    allowed: 'v.object({...}), which rejects unknown keys, or .rest() with a validating schema',
  },
} satisfies Record<string, SchemaFormText>;
