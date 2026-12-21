import { describe, expect, it } from 'vitest';
import { classAnnotations } from './class-annotations.mts';
import { annotatedClass, u2 } from './test-support/annotated-class.mts';

const MISSING_INDEX = 4000;

function tagged(element: string, tag: string, ...parts: Buffer[]) {
  return (constants: { utf(text: string): number }): Buffer =>
    Buffer.concat([u2(constants.utf(element)), Buffer.from(tag), ...parts]);
}

describe('class annotation reading', () => {
  it('skips enum, constant, nested and array values and keeps the strings around them', () => {
    const bytes = annotatedClass({
      name: 'com/lib/Mixed',
      onClass: [
        {
          type: 'com/lib/Mixed$Marker',
          strings: { name: 'kept' },
          pairs: [
            tagged('kind', 'e', u2(1), u2(1)),
            tagged('count', 'I', u2(1)),
            tagged('inner', '@', u2(1), u2(0)),
            tagged('list', '[', u2(2), Buffer.from('I'), u2(1), Buffer.from('s'), u2(1)),
          ],
        },
      ],
    });
    const read = classAnnotations(bytes);
    expect(read.onClass).toEqual([
      { type: 'com/lib/Mixed$Marker', strings: { name: ['kept'], list: ['com/lib/Mixed'] } },
    ]);
  });

  it('keeps a type that is not an object descriptor as it is', () => {
    const read = classAnnotations(
      annotatedClass({ name: 'com/lib/Odd', onClass: [{ type: 'ignored', descriptor: 'Z' }] }),
    );
    expect(read.onClass).toEqual([{ type: 'Z', strings: {} }]);
  });

  it('reads annotations on members and on their parameters and skips other attributes', () => {
    const read = classAnnotations(
      annotatedClass({
        name: 'com/lib/Holder',
        onField: [{ type: 'com/lib/Field', strings: { value: 'a' } }],
        onParameters: [[{ type: 'com/lib/Param', strings: { value: 'b' } }], []],
        otherAttribute: true,
      }),
    );
    expect(read.onMembers).toEqual([
      { type: 'com/lib/Field', strings: { value: ['a'] } },
      { type: 'com/lib/Param', strings: { value: ['b'] } },
    ]);
  });

  it('reads an unknown constant index as empty text', () => {
    const read = classAnnotations(
      annotatedClass({
        name: 'com/lib/Dangling',
        onClass: [
          {
            type: 'com/lib/Dangling$Marker',
            pairs: [
              () =>
                Buffer.concat([
                  u2(MISSING_INDEX),
                  Buffer.from('['),
                  u2(1),
                  Buffer.from('s'),
                  u2(MISSING_INDEX),
                ]),
            ],
          },
        ],
      }),
    );
    expect(read.onClass).toEqual([{ type: 'com/lib/Dangling$Marker', strings: { '': [''] } }]);
  });
});
