import { describe, expect, it } from 'vitest';
import { sharedWithin, withSharedInputs } from './shared-inputs.mts';

function counted() {
  const calls: string[] = [];
  const build = sharedWithin(
    (name: string, owner: object) => {
      calls.push(name);
      return { name, owner };
    },
    (name, owner) => [name, owner],
  );
  return { calls, build };
}

describe('inputs shared within one analysis', () => {
  it('builds each input once inside a scope and keys objects by identity', () => {
    const { calls, build } = counted();
    const owner = {};
    const [first, again, other] = withSharedInputs(() => [
      build('a', owner),
      build('a', owner),
      build('a', {}),
    ]);

    expect(again).toBe(first);
    expect(other).not.toBe(first);
    expect(calls).toEqual(['a', 'a']);
  });

  it('builds afresh outside a scope and in each new scope', () => {
    const { calls, build } = counted();
    const owner = {};
    build('a', owner);
    build('a', owner);
    withSharedInputs(() => build('a', owner));
    withSharedInputs(() => build('a', owner));

    expect(calls).toEqual(['a', 'a', 'a', 'a']);
  });

  it('keeps nothing from a build that failed', () => {
    let failing = true;
    const build = sharedWithin(
      () => {
        if (failing) {
          throw new Error('not yet');
        }
        return 'built';
      },
      () => [],
    );

    withSharedInputs(() => {
      expect(() => build()).toThrow('not yet');
      failing = false;
      expect(build()).toBe('built');
    });
  });
});
