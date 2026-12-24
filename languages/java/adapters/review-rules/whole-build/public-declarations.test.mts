import { describe, expect, it } from 'vitest';
import { parseSource } from './public-declarations.mts';

describe('the declarations of a source with a closing brace too many', () => {
  it('still reads the public type and its signature after it', () => {
    const text = 'package shop;\n}\npublic class Left extends Base {\n}\n';

    expect(parseSource(text)).toEqual({
      packageName: 'shop',
      types: [{ name: 'Left', line: 3, isPublic: true, supertypes: ['Base'] }],
      signatures: new Set(['public', 'class', 'Left', 'extends', 'Base']),
      imports: [],
      annotated: false,
      hasMain: false,
      serialVersioned: false,
      reflectable: false,
    });
  });
});
