import { describe, expect, it } from 'vitest';
import { readOnce, withFrozenReads } from './frozen-reads.mts';

function counted() {
  const asked: string[] = [];
  const read = readOnce((key: string) => {
    asked.push(key);
    return asked.length;
  });
  return { asked, read };
}

describe('withFrozenReads', () => {
  it('reads each key once while the files stand still, also in a nested call', () => {
    const { asked, read } = counted();
    const answers = withFrozenReads(() => [read('a'), withFrozenReads(() => read('a')), read('b')]);
    expect(answers).toStrictEqual([1, 1, 2]);
    expect(asked).toStrictEqual(['a', 'b']);
  });

  it('reads again outside, and in the next call', () => {
    const { asked, read } = counted();
    withFrozenReads(() => read('a'));
    read('a');
    withFrozenReads(() => read('a'));
    expect(asked).toStrictEqual(['a', 'a', 'a']);
  });

  it('forgets the answers when the work fails', () => {
    const { asked, read } = counted();
    expect(() =>
      withFrozenReads(() => {
        read('a');
        throw new Error('stopped');
      }),
    ).toThrow('stopped');
    read('a');
    expect(asked).toStrictEqual(['a', 'a']);
  });
});
