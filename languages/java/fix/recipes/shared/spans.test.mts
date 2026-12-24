import { describe, expect, it } from 'vitest';
import { removalSpan } from './spans.mts';

function removed(text: string, piece: string): string {
  const at = text.indexOf(piece);
  const span = removalSpan(text, at, at + piece.length);
  return `${text.slice(0, span.start)}${span.text}${text.slice(span.end)}`;
}

describe('removalSpan', () => {
  it.each([
    ['the whole line of code that stands alone', 'a;\nx();\nb;\n', 'x();', 'a;\nb;\n'],
    ['the last line of a file without a newline', 'a;\nx();', 'x();', 'a;\n'],
    ['the space before code that ends its line', 'a; x();\n', 'x();', 'a;\n'],
    ['code that opens its line', 'x(); a;\n', 'x();', 'a;\n'],
    ['code between two words, keeping them apart', 'else(x)y\n', '(x)', 'else y\n'],
    ['code between two operators, keeping them apart', 'a -x-b\n', 'x', 'a - -b\n'],
  ])('takes %s', (_case, text, piece, expected) => {
    expect(removed(text, piece)).toBe(expected);
  });
});
