import { beforeAll, describe, expect, it } from 'vitest';
import type { Edit } from '../../extract-types.mts';
import { wholeExtraction } from '../../extract/kotlin/whole.mts';
import { pairOf } from '../../extract/syntax.mts';
import { withReplacements } from '../../../../../../shared/fix/recipes/extract/text.mts';
import { present } from '../../tree/nodes.mts';
import { functionsIn, kotlinTree, type KotlinTree } from './test-support/kotlin-tree.mts';

const trees: KotlinTree[] = [];

beforeAll(async () => {
  trees.push(await kotlinTree());
});

function extracted(text: string, engineHoles: number, claimed = new Set<string>()): unknown {
  const root = present(trees[0])(text);
  const result = wholeExtraction({
    methods: pairOf(functionsIn(root)),
    runs: [],
    label: 'first',
    engineHoles,
    root,
    text,
    claimed,
  });
  return result.declined === undefined
    ? withReplacements(
        text,
        result.edits.map(({ start, end, text: replacement }: Edit) => ({
          start,
          end,
          text: replacement,
        })),
      )
    : result.declined;
}

type Shape = { readonly head?: string; readonly body: (word: string) => string };

function pair({ head = '()', body }: Shape, other: Shape['body'] = body): string {
  return `fun first${head}${body('a')}\n\nfun second${head}${other('b')}\n`;
}

const UNIT_BODY = (word: string): string => ` {\n    log("${word}")\n}`;

describe('extracting two whole Kotlin functions', () => {
  it('turns block bodies without a return type into calls without return', () => {
    expect(extracted(pair({ body: UNIT_BODY }), 1)).toMatchInlineSnapshot(`
      "fun first() {
          sharedFirst("a")
      }

      private fun sharedFirst(text: String) {
          log(text)
      }

      fun second() {
          sharedFirst("b")
      }
      "
    `);
  });

  it('returns the call from block bodies with a return type and moves their own comments', () => {
    const body = (word: string): string =>
      ` {\n    // keeps ${word}\n    return tag("${word}", id)\n}`;
    expect(extracted(pair({ head: '(id: Int): String ', body }), 1)).toMatchInlineSnapshot(`
      "fun first(id: Int): String  {
          return sharedFirst(id, "a")
      }

      private fun sharedFirst(id: Int, text: String): String {
          // keeps a
          return tag(text, id)
      }

      fun second(id: Int): String  {
          // keeps b
          return sharedFirst(id, "b")
      }
      "
    `);
  });

  it('replaces expression bodies with a call', () => {
    const body = (word: string): string => ` = tag("${word}")`;
    expect(extracted(pair({ head: '(): String', body }), 1)).toMatchInlineSnapshot(`
      "fun first(): String = sharedFirst("a")

      private fun sharedFirst(text: String): String = tag(text)

      fun second(): String = sharedFirst("b")
      "
    `);
  });

  it('keeps suspend on the shared function', () => {
    const source = pair({ body: UNIT_BODY }).replaceAll('fun ', 'suspend fun ');
    expect(extracted(source, 1)).toMatchInlineSnapshot(`
      "suspend fun first() {
          sharedFirst("a")
      }

      private suspend fun sharedFirst(text: String) {
          log(text)
      }

      suspend fun second() {
          sharedFirst("b")
      }
      "
    `);
  });

  it('claims the name it gives the shared function', () => {
    const claimed = new Set<string>();
    extracted(pair({ body: UNIT_BODY }), 1, claimed);
    expect([...claimed]).toEqual(['sharedFirst']);
  });

  it.each([
    [
      'bodies that declare a local function',
      pair({ body: () => ' {\n    fun local() {}\n}' }),
      0,
      'the code declares a local function or type, or calls super or contract',
    ],
    [
      'an expression body that would lose a comment',
      pair({ head: '(): Int', body: () => ' = 1' }, () => ' =\n    // only here\n    1'),
      0,
      'a comment would be lost',
    ],
    [
      'expression bodies without a return type',
      pair({ body: () => ' = 1' }),
      0,
      'a function has no declared return type',
    ],
    [
      'different return types',
      'fun first(): Int = 1\n\nfun second(): Long = 1\n',
      0,
      'the copies return different types',
    ],
    [
      'a generic function',
      pair({ head: '() ', body: UNIT_BODY }).replaceAll('fun ', 'fun <T> '),
      1,
      'a function has type parameters or a receiver',
    ],
    [
      'bodies that differ by another number of values than the rule found',
      pair({ body: UNIT_BODY }),
      2,
      'the differing values do not match the ones the rule found',
    ],
    [
      'bodies that call differently named members',
      'fun first() {\n    box.open()\n}\n\nfun second() {\n    box.shut()\n}\n',
      0,
      'the copies call or read differently named members',
    ],
    [
      'a shared function whose name is taken',
      `${pair({ body: UNIT_BODY })}\nfun sharedFirst() {}\n`,
      1,
      'the name of the shared function would collide',
    ],
  ])('declines %s', (_name, source, holes, reason) => {
    expect(extracted(source, holes)).toBe(reason);
  });
});
