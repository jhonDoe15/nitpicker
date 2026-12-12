import { expect, test } from 'vitest';

test('valid and invalid expects', async () => {
  expect();
  expect(1, 'why').toBe(1);
  expect(1, `why`).toBe(1);
  expect(1, 2, 3).toBe(1);
  expect.poll(() => 1, { timeout: 10 }).toBe(1);
  expect(1);
  expect(1).toBe;
  expect(1).not;
  expect(1).not.not.toBe(1);
  expect(1).resolves.rejects.toBe(1);
  expect(1).foo.toBe(1);
  expect(Promise.resolve(1)).resolves.toBe(1);
  await expect(Promise.resolve(1)).resolves.toBe(1);
  Promise.all([expect(Promise.resolve(1)).resolves.toBe(1), expect(Promise.resolve(2)).resolves.toBe(2)]);
  await Promise.all([expect(Promise.resolve(1)).resolves.toBe(1)]);
  expect(Promise.resolve(1)).resolves.toBe(1).then(() => {});
  const pending = expect(Promise.resolve(1)).rejects.toThrow();
  expect.soft(1).toBe(1);
  expect(1).to.be.equal(1);
  expect(1).toBe(1).foo();
  expectTypeOf(1).not.not.toEqualTypeOf<number>();
  expectTypeOf(1).toBeNumber;
  return expect(Promise.resolve(1)).resolves.toBe(1);
});

test('returns a promise of an assertion', () => {
  return expect(Promise.resolve(1)).resolves.toBe(1);
});

test('arrow body', () => expect(Promise.resolve(1)).resolves.toBe(1));

test('conditional return', (done) => (Math.random() ? expect(Promise.resolve(1)).resolves.toBe(1) : done()));
