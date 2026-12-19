import { describe, expect, it } from 'vitest';
import { decodedValue, encodedText, type Reference } from './rule-data.mts';

const plugin = { rules: {} };
const parser = { parseForESLint: () => ({}) };
const references = new Map<object, Reference>([
  [plugin, { $plugin: 'eslint-plugin-sample' }],
  [parser, { $parser: 'sample-parser' }],
]);

function resolved(reference: Reference): unknown {
  return '$plugin' in reference ? plugin : parser;
}

describe('the registry data format', () => {
  it('round-trips numbers JSON cannot hold, references and plain values, leaving undefined fields out', () => {
    const value = {
      schema: [{ enum: [Number.NaN, Number.POSITIVE_INFINITY, 1], required: undefined }],
      plugins: { sample: plugin },
      languageOptions: { parser },
      list: [undefined, 'a'],
    };
    const encoded: unknown = JSON.parse(encodedText(value, references));

    expect(decodedValue(encoded, resolved)).toEqual({
      schema: [{ enum: [Number.NaN, Number.POSITIVE_INFINITY, 1] }],
      plugins: { sample: plugin },
      languageOptions: { parser },
      list: [null, 'a'],
    });
  });

  it('refuses what it cannot hold instead of dropping it', () => {
    expect(() => encodedText({ meta: { check: () => true } }, references)).toThrow(
      '`check` is a function',
    );
    expect(() => encodedText({ pattern: /a/u }, references)).toThrow(
      '`pattern` is not a plain object',
    );
  });
});
