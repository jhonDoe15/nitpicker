import { describe, expect, it, test } from 'vitest';
import { it as base } from 'vitest';

const extended = base.extend({ value: 1 });

describe('a suite', () => {
  it('has no assertion', () => {
    const value = 1 + 1;
  });
  it('has no assertion', () => {
    expect(1).toBe(1);
  });
  test.todo('later');
  test.skip('skipped', () => {});
  extended('extended test without assertion', () => {});
  it('asserts through assert', () => {
    assert.equal(1, 1);
  });
  it('asserts types', () => {
    expectTypeOf(1).toEqualTypeOf<number>();
  });
  describe('a suite', () => {});
  describe('a suite', () => {});
  it.each([1, 2])('case %s', (value) => {
    expect(value).toBeTruthy();
  });
  it.each([1, 2])('case %s', (value) => {
    expect(value).toBeTruthy();
  });
});

function helper() {
  expect(true).toBe(true);
}

test('calls a helper', helper);
test('calls a helper too', () => helper());

describe('conditions', () => {
  it('branches', () => {
    if (Math.random() > 0.5) {
      expect(1).toBe(1);
    }
    const flag = Math.random() > 0.5 ? expect(1).toBe(1) : null;
    switch (flag) {
      case null:
        expect(flag).toBeNull();
        break;
    }
    try {
      JSON.parse('{');
    } catch (error) {
      expect(error).toBeInstanceOf(Error);
    }
  });
  it('catches a promise', async () => {
    await Promise.reject(new Error('x')).catch((error) => expect(error).toBeDefined());
  });
  it('counts assertions', () => {
    expect.assertions(1);
    if (Math.random() > 2) {
      expect(1).toBe(1);
    }
  });
});

function sharedTest(name: string) {
  it(name, () => {
    if (name) {
      expect(name).toBeTruthy();
    }
  });
}

sharedTest('shared');
