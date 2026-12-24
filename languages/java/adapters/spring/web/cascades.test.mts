import { describe, expect, it } from 'vitest';
import { cascadedTypeTexts } from './cascades.mts';

describe('cascadedTypeTexts', () => {
  it('reads member and element types past annotations, modifiers, generics and arrays', () => {
    expect(
      cascadedTypeTexts(
        '@Valid @Size(max = 2) private final Map<String, List<Line>> lines; @Valid Line[] more; List<@Valid Item> items;',
      ).map((type) => type.trim()),
    ).toEqual(['Map<String, List<Line>>', 'Line', 'Item']);
  });

  it('reads nothing where no type or member name follows', () => {
    expect(['@Valid ', '@Valid List<Line; }', '@Valid Line'].map(cascadedTypeTexts)).toEqual([
      [],
      [],
      [],
    ]);
  });
});
