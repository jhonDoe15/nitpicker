import { format } from 'prettier';
import { describe, expect, it } from 'vitest';
import { isFormattedJson, isJsonFile } from './formatted-json.mts';

const WIDTH = 30;
const FILE = 'values.json';

const NUMBERS = '[1000, 2000, -3000, 4.5, 60000, 70000, 80000]';
const TEXTS = [
  '{}',
  '[]',
  '{ "a": 1, "b": [true, null] }',
  '{ "a": 1, "bbbbbbbbbbbb": "ccccccccc" }',
  '{\n"a": { "b": 1 } }',
  '{ "a": {\n"b": 1 } }',
  '{ "a": 1,\n\n\n"b": 2 }',
  '["aaaaaaa", "bbbbbbb", "ccccc"]',
  '["aaaaaaa",\n\n"bbbbbbb", "ccccccccc"]',
  '["a",\n\n"b"]',
  NUMBERS,
  `{ "numbers": ${NUMBERS} }`,
  '[{ "a": 1, "b": 2 }, { "a": 1, "b": 2 }]',
  '[{ "a": 1 }, { "a": 1, "b": 2 }]',
  '[[1, 2], [3, 4]]',
  '[[1, 2], { "a": 1, "b": 2 }]',
  '[{\n"a": 1 }]',
  '{ "key": "a text that is wider than the line" }',
  '"text"',
];

describe('JSON that Prettier keeps', () => {
  it.each(TEXTS)('is told from JSON it changes: %j', async (text) => {
    const formatted = await format(text, { filepath: FILE, printWidth: WIDTH });

    expect(isFormattedJson(FILE, formatted, WIDTH)).toBe(true);
    expect(isFormattedJson(FILE, text, WIDTH)).toBe(formatted === text);
    expect(isFormattedJson(FILE, `${formatted}\n`, WIDTH)).toBe(false);
  });

  it.each([
    ['a comment', '// note\n{ "a": 1 }\n'],
    ['a number written another way', '[1.0]\n'],
    ['a trailing comma', '[1,]\n'],
    ['a character of unknown width at the line end', '["aaaaaaaaaaaaaaaaaaaaaaaa", "é"]\n'],
    ['groups of numbers', '[\n  1000, 2000, 3000, 4000,\n\n  5000, 6000\n]\n'],
    ['Windows line ends', '{ "a": 1 }\r\n'],
    ['no value', ''],
  ])('is not claimed with %s', (_name, text) => {
    expect(isFormattedJson(FILE, text, WIDTH)).toBe(false);
  });

  it.each([
    '{ "a": [1, 2], "b": {}, "c": [] }',
    '{\n  "a": [\n    1,\n    2\n  ],\n  "b": {},\n  "c": []\n}\n',
    '{\n  "a": 1,\n\n  "b": 2\n}\n',
    '{\n  "2": 1,\n  "1": 2\n}\n',
  ])('is judged as JSON.stringify prints it in a package file: %j', async (text) => {
    const file = 'b/package.json';
    const formatted = await format(text, { filepath: file, printWidth: WIDTH });

    expect(isFormattedJson(file, text, WIDTH)).toBe(formatted === text && !text.includes('"2"'));
  });

  it('is not read from other files', () => {
    expect(['a.json', 'b/package.json', 'a.jsonc', 'a.yaml'].filter(isJsonFile)).toEqual([
      'a.json',
      'b/package.json',
    ]);
  });
});
