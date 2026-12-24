import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import { callUntyped, type JavaFinding } from '../../../typed/java-values.mts';
import { withoutRuntimeCryptoKeys } from './crypto-key-filter.mts';

const KEY_FILE = 'Keys.java';

const KEY_RULE = 'HardCodedCryptoKey';

const SOURCE = readFileSync(new URL('./fixtures/Keys.java', import.meta.url), 'utf8');
function sourceText(): string {
  return SOURCE;
}
const lines = SOURCE.split('\n');

function at(marker: string, needle = '"'): JavaFinding {
  const line = lines.findIndex((row) => row.includes(`// ${marker}`)) + 1;
  const column = (lines[line - 1] ?? '').indexOf(needle) + 1;
  return {
    tool: 'pmd',
    rule: KEY_RULE,
    path: KEY_FILE,
    location: { line, column },
    marker,
  };
}

function without(
  found: readonly object[],
  reader: { readonly sourceText: (file: string) => string | undefined } = { sourceText },
): readonly unknown[] {
  return listOf(callUntyped(withoutRuntimeCryptoKeys, found, reader));
}

function kept(...markers: readonly string[]): unknown[] {
  return without(markers.map((marker) => at(marker))).map((finding) => fieldOf(finding, 'marker'));
}

describe('withoutRuntimeCryptoKeys', () => {
  it('drops a key built from a parameter, a field, a call or the environment', () => {
    expect(
      kept('param', 'inline', 'field', 'env', 'call', 'viaLocal', 'member', 'envConstant'),
    ).toEqual([]);
  });

  it('keeps a key made only of literals and constants', () => {
    const markers = [
      'literal',
      'constant',
      'bytes',
      'decoded',
      'localLiteral',
      'scoped',
      'thisField',
    ];

    expect(kept(...markers)).toEqual(markers);
  });

  it('keeps a hex byte array key, which is a literal', () => {
    const found = [at('hexInline', '0x01'), at('hexLocal', '0x1'), at('hexCast', '(byte)')];

    expect(without(found).map((finding) => fieldOf(finding, 'marker'))).toEqual([
      'hexInline',
      'hexLocal',
      'hexCast',
    ]);
  });

  it('keeps findings of other rules, other tools and unreadable sources', () => {
    const other = { ...at('param'), rule: 'Other' };
    const foreign = { ...at('param'), tool: 'spotbugs' };
    const unplaced = { tool: 'pmd', rule: KEY_RULE, path: KEY_FILE };

    expect(without([other, foreign, unplaced])).toHaveLength(3);
    expect(without([at('param')], { sourceText: () => undefined })).toHaveLength(1);
  });
});

function dropped(source: string, location?: object): boolean {
  const offset = source.indexOf('new SecretKeySpec');
  const rows = source.slice(0, offset).split('\n');
  const found = {
    tool: 'pmd',
    rule: KEY_RULE,
    path: KEY_FILE,
    location: location ?? { line: rows.length, column: (rows.at(-1)?.length ?? 0) + 1 },
  };
  return without([found], { sourceText: () => source }).length === 0;
}

const BUILD = 'new SecretKeySpec(key, "AES")';

describe('the statement withoutRuntimeCryptoKeys reads', () => {
  it.each([
    ['after a method', `class K { void a() {} void b(byte[] key) { ${BUILD}; } }`],
    ['after a block', `class K { void b(byte[] key) { if (on) { run(); } ${BUILD}; } }`],
    ['after nested blocks', `class K { void b(byte[] key) { if (on) { if (on) {} } ${BUILD}; } }`],
    ['after a lambda', `class K { void b(byte[] key) { run(() -> { go(); }); ${BUILD}; } }`],
    ['after a stray brace', `} ${BUILD};`],
    ['after an array in the same call', `void b(byte[] key) { use(new byte[] {1}, ${BUILD}); }`],
    ['in a method that never closes', `class K { void b(byte[] key) { ${BUILD};`],
    ['at the start of the file', `${BUILD};`],
  ])('is found %s', (_place, source) => {
    expect(dropped(source.replace('class K {', 'class K { byte[] key = load();'))).toBe(true);
  });

  it('is not read when it never ends', () => {
    expect(dropped(`class K { void b(byte[] key) { ${BUILD} } }`)).toBe(false);
  });

  it('starts at the top of the file when the finding has no line or column', () => {
    expect(dropped(`${BUILD};`, {})).toBe(true);
  });
});

describe('the values withoutRuntimeCryptoKeys follows', () => {
  function body(statements: readonly string[]): string {
    return `class K { void b(byte[] given) { ${statements.join(' ')} } }`;
  }

  it('keeps a key read from a constant of another class', () => {
    expect(dropped(body(['new SecretKeySpec(decode("ab").SECRET_KEY, "AES");']))).toBe(false);
  });

  it('drops a key behind more variables than it follows', () => {
    const chain = Array.from(
      { length: 70 },
      (_, step) => `String v${String(step + 1)} = v${String(step)};`,
    );

    expect(dropped(body(['String v0 = "k";', ...chain, 'new SecretKeySpec(v70, "AES");']))).toBe(
      true,
    );
  });
});
