import { describe, expect, it } from 'vitest';
import { beginsWithMark, decodedText } from './marked-text.mts';

const TEXT = 'const café = "𝄞";\n';

const ENCODED = {
  'UTF-8 with a mark': Buffer.from(`\uFEFF${TEXT}`),
  'UTF-16 little endian': Buffer.from(`\uFEFF${TEXT}`, 'utf16le'),
  'UTF-16 big endian': Buffer.from(`\uFEFF${TEXT}`, 'utf16le').swap16(),
};

describe('decodedText', () => {
  it.each(Object.entries(ENCODED))('reads %s without its mark', (_name, bytes) => {
    expect(beginsWithMark(bytes)).toBe(true);
    expect(decodedText(bytes)).toBe(TEXT);
  });

  it.each(['', 'a', TEXT])('reads %j, which has no mark, as UTF-8', (text) => {
    expect(beginsWithMark(Buffer.from(text))).toBe(false);
    expect(decodedText(Buffer.from(text))).toBe(text);
  });
});
