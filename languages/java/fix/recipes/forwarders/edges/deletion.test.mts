import { describe, expect, it } from 'vitest';
import { FACADE, STRINGS, TARGET, WRAPPER, facade, run } from './test-support/edge-sources.mts';

function fixed(source: string): string {
  return run({ [STRINGS]: TARGET, [FACADE]: source }).read(FACADE);
}

describe('removing a forwarding wrapper', () => {
  it.each([
    [
      'the blank line before it when it is the last member',
      facade(`  int size;\n\n${WRAPPER}`),
      facade('  int size;\n'),
    ],
    [
      'only itself when a member follows the opening brace directly',
      facade(`${WRAPPER}  int size;\n`),
      facade('  int size;\n'),
    ],
    [
      'a plain block comment behind, which is not its doc comment',
      facade(`  /* why */\n${WRAPPER}`),
      facade('  /* why */\n'),
    ],
    [
      'a doc comment that starts behind other code with it, keeping that code',
      facade(`  int size; /** Trims. */\n${WRAPPER}`),
      'package shop;\n\nfinal class Facade {\n  int size; }\n',
    ],
  ])('takes %s', (_case, source, expected) => {
    expect(fixed(source)).toBe(expected);
  });

  it('leaves a wrapper that shares the last line of a file with its class', () => {
    const source =
      'final class Facade { static String trim(String text) { return Strings.trim(text); } }';

    const result = run({ [STRINGS]: TARGET, [FACADE]: source });

    expect(result.notes).toEqual(['another declaration shares a line with it']);
    expect(result.read(FACADE)).toBe(source);
  });
});
