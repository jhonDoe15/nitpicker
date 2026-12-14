test('valid and invalid expects', async () => {
  expect();
  expect().toBe(1);
  expect(1, 'why').toBe(1);
  expect(1, 2, 3).toBe(1);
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
  return expect(Promise.resolve(1)).resolves.toBe(1);
});
