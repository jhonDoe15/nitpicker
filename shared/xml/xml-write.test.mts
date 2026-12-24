import { describe, expect, it } from 'vitest';
import { element, renderXml } from './xml-write.mts';

describe('renderXml', () => {
  it('writes an attribute without a value as empty', () => {
    expect(renderXml(element('a', { one: undefined }))).toBe('<a one=""/>');
  });
});
