import { describe, expect, it } from 'vitest';
import { textIndex } from '../source-facts/source-index.mts';
import { serialisedTypes } from './serialised-types.mts';

function written(declaration: string, name: string): string[] {
  const text = `class Writer {\n  void write() {\n    ${declaration}\n    gson.toJson(${name});\n  }\n}\n`;
  return serialisedTypes(textIndex([{ file: 'Writer.java', text }]));
}

describe('serialisedTypes', () => {
  it('names no type for a file whose source cannot be read', () => {
    expect(serialisedTypes({ files: () => ['Gone.java'], source: () => undefined })).toEqual([]);
  });

  it.each(['event', 'ev$nt', 'event$'])('reads the declared type of %s', (name) => {
    expect(written(`Event ${name} = load();`, name)).toEqual(['Event']);
  });

  it('reads the type a var named with a dollar is created from', () => {
    expect(written('var ev$nt = new Event();', 'ev$nt')).toEqual(['Event']);
  });

  it('does not take the type of a longer name that starts the same', () => {
    expect(written('Other event$2 = load();', 'event')).toEqual([]);
  });
});
