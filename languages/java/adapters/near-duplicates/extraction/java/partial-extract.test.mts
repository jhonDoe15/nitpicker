import { describe, expect, it } from 'vitest';
import { withReplacements } from '../../../../../../shared/fix/recipes/extract/text.mts';
import { forcedPartial } from '../../test-support/forced-partial.mts';

type Copy = { readonly type?: string; readonly body: readonly string[] };

function source(...copies: readonly Copy[]): string {
  const members = copies.map(
    ({ type = 'int', body }, index) =>
      `    ${type} m${String(index)}(int p) {\n${body.map((line) => `        ${line}`).join('\n')}\n    }`,
  );
  return `class A {\n${members.join('\n')}\n}\n`;
}

function extracted(text: string, spans: readonly (readonly [number, number])[], engineHoles = 0) {
  return forcedPartial(text, {
    methods: ['m0', 'm1'],
    runs: spans.map(([start, end]) => ({ start, end })),
    engineHoles,
  });
}

const RETURNING = { body: ['int n = p + 1;', 'return n;'] };
const FIRST_CALL = 'g(p);';
const LAST_CALL = 'h();';
const CALLING = { body: [FIRST_CALL, LAST_CALL] };
const SHORT: readonly (readonly [number, number])[] = [
  [3, 4],
  [7, 8],
];

describe('extracting a run shared by two Java methods', () => {
  it('returns the value of the shared method from both copies', async () => {
    const text = source(RETURNING, RETURNING);
    const result = await extracted(text, SHORT);
    expect(result.edits === undefined ? result : withReplacements(text, result.edits))
      .toMatchInlineSnapshot(`
      "class A {
          int m0(int p) {
              return sharedM0Steps(p);
          }

          private static int sharedM0Steps(int p) {
              int n = p + 1;
              return n;
          }
          int m1(int p) {
              return sharedM0Steps(p);
          }
      }
      "
    `);
  });

  it.each([
    [
      'a run that is not a whole list of statements',
      source(CALLING, CALLING),
      [
        [3, 9],
        [7, 8],
      ],
      'a run is not a whole list of statements in a block',
    ],
    [
      'runs of different lengths',
      source(CALLING, CALLING),
      [
        [3, 4],
        [7, 7],
      ],
      'the runs have different numbers of statements',
    ],
    [
      'a run inside a try that catches',
      source({ body: ['try {', FIRST_CALL, '} catch (E e) {}'] }, { body: ['g(p);'] }),
      [
        [4, 4],
        [8, 8],
      ],
      'a run sits in a try block with a catch clause',
    ],
    [
      'runs returning from methods of different types',
      source(RETURNING, { type: 'long', ...RETURNING }),
      SHORT,
      'the runs produce different values',
    ],
    [
      'an input with another type in each copy',
      source(
        { body: ['int k = 0;', 'g(k);', LAST_CALL] },
        { body: ['long k = 0;', 'g(k);', LAST_CALL] },
      ),
      [
        [4, 5],
        [9, 10],
      ],
      'an input of the run has no declared type, or a different one in each copy',
    ],
  ] as const)('declines %s', async (_name, text, spans, declined) => {
    expect(await extracted(text, spans)).toEqual({ declined });
  });

  it('declines a number of differing values other than the rule found', async () => {
    expect(await extracted(source(CALLING, CALLING), SHORT, 3)).toEqual({
      declined: 'the differing values do not match the ones the rule found',
    });
  });
});
