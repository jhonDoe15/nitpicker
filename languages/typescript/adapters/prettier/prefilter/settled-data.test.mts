import { format } from 'prettier';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { settledFiles } from './settled-files.mts';

const WIDTH = 30;
const FILE = 'values.json';
const project = scratchTrees('nitpicker-prettier-json-');

function isKept(file: string, text: string, options: object = { printWidth: WIDTH }): boolean {
  const settled = settledFiles({
    projectRoot: project({ [file]: text }),
    environment: process.env,
    files: [{ file, prettierConfig: JSON.stringify(options) }],
  });
  return settled?.has(file) === true;
}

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

    expect(isKept(FILE, formatted)).toBe(true);
    expect(isKept(FILE, text)).toBe(formatted === text);
    expect(isKept(FILE, `${formatted}\n`)).toBe(false);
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
    expect(isKept(FILE, text)).toBe(false);
  });

  it.each([
    '{ "a": [1, 2], "b": {}, "c": [] }',
    '{\n  "a": [\n    1,\n    2\n  ],\n  "b": {},\n  "c": []\n}\n',
    '{\n  "a": 1,\n\n  "b": 2\n}\n',
    '{\n  "2": 1,\n  "1": 2\n}\n',
  ])('is judged as JSON.stringify prints it in a package file: %j', async (text) => {
    const file = 'b/package.json';
    const formatted = await format(text, { filepath: file, printWidth: WIDTH });

    expect(isKept(file, text)).toBe(formatted === text && !text.includes('"2"'));
  });
});

const YAML_TEXTS = [
  'a: 1\n',
  'a:\n  - b\n  - c: d\n    e: f\n',
  '# head\n\na: 1\n',
  "a: 'b'\n",
  'a: "b"\n',
  'a:  1\n',
  'a:\n- b\n',
  'a: 1 # note\n',
  'a: |\n  b\n\n  c\n',
  'a: word word word word word word word word\n',
  'a: { b: 1 }\n',
  'a: 1\n\n\nb: 2\n',
  'a: >\n  b\n  c\n',
  'a: "it\'s"\n',
  'a: \'it\'\'s\'\n',
];

describe('YAML that Prettier keeps', () => {
  it.each([true, false])(
    'is never passed when Prettier changes it, single quotes %j',
    async (single) => {
      const options = { printWidth: WIDTH, singleQuote: single };
      const kept = YAML_TEXTS.filter((text) => isKept('values.yaml', text, options));
      const changed = await Promise.all(
        kept.map(async (text) => (await format(text, { ...options, filepath: 'a.yaml' })) !== text),
      );

      expect(changed).not.toContain(true);
      expect(kept).toHaveLength(8);
    },
  );
});
