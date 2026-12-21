import { describe, expect, it } from 'vitest';
import { classAnnotations } from './class-annotations.mts';
import { annotatedClass } from './test-support/annotated-class.mts';

const TYPE = 'com/lib/Marker';

describe('class annotations', () => {
  it('keeps a type descriptor that is not an object type as it is', () => {
    const read = classAnnotations(
      annotatedClass({ name: 'com/lib/A', onClass: [{ type: { index: 0 } }] }),
    );
    expect(read.onClass.map(({ type }) => type)).toEqual(['']);
    const primitive = classAnnotations(
      annotatedClass({ name: 'com/lib/A', onClass: [{ type: { raw: 'I' } }] }),
    );
    expect(primitive.onClass.map(({ type }) => type)).toEqual(['I']);
  });

  it('skips enum, number, nested annotation and mixed array values and keeps the strings around them', () => {
    const read = classAnnotations(
      annotatedClass({
        name: 'com/lib/A',
        onClass: [
          {
            type: TYPE,
            strings: { first: 'a' },
            elements: [
              { name: 'mode', value: { kind: 'enum' } },
              { name: 'count', value: { kind: 'int' } },
              {
                name: 'nested',
                value: {
                  kind: 'annotation',
                  annotation: { type: 'com/lib/Inner', strings: { ignored: 'x' } },
                },
              },
              {
                name: 'mixed',
                value: {
                  kind: 'array',
                  items: [
                    { kind: 'string', text: 'one' },
                    { kind: 'enum' },
                    { kind: 'string', text: { index: 0 } },
                  ],
                },
              },
              { name: 'first', value: { kind: 'string', text: 'b' } },
              { name: { index: 0 }, value: { kind: 'string', text: 'unnamed' } },
            ],
          },
        ],
      }),
    );
    expect(read.onClass).toEqual([
      {
        type: TYPE,
        strings: { first: ['a', 'b'], mixed: ['one', ''], '': ['unnamed'] },
      },
    ]);
  });

  it('reads parameter annotations of methods and skips attributes it does not know', () => {
    const read = classAnnotations(
      annotatedClass({
        name: 'com/lib/A',
        onField: [{ type: TYPE, strings: { value: 'field' } }],
        onMethodParameters: [[{ type: TYPE, strings: { value: 'p1' } }], []],
        skippedAttributes: ['SourceFile', { index: 0 }],
      }),
    );
    expect(read.onMembers.map(({ strings }) => strings)).toEqual([
      { value: ['field'] },
      { value: ['p1'] },
    ]);
    expect(read.onClass).toEqual([]);
  });
});
