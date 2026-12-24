import { describe, expect, it } from 'vitest';
import { maskJavaSource } from './java-masking.mts';

describe('maskJavaSource', () => {
  it('blanks a text block but keeps its quotes and line breaks', () => {
    const source = 'String sql = """\n  delete { x }\n  """;';

    expect(maskJavaSource(source)).toBe('String sql = """\n              \n  """;');
  });
});
