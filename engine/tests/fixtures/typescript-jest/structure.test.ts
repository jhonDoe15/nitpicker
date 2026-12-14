describe('suite', () => {
  it('no assertion', () => {});
  it('asserts', () => {
    expect(1).toBe(1);
  });
  it('asserts', () => {
    expect(2).toBe(2);
  });
  it.skip('skipped without assertion', () => {});
  it.todo('later');
  it.each([1, 2])('each %s', (value) => {
    expect(value).toBeTruthy();
  });
  test('conditional', () => {
    if (Math.random() > 0.5) {
      expect(1).toBe(1);
    }
    const value = Math.random() ? 1 : 2;
    expect(value).toBe(1);
  });
  it('catches', async () => {
    await Promise.resolve().catch(() => {
      expect(1).toBe(1);
    });
  });
  describe('nested', () => {
    it('asserts', () => {
      expect(1).toBe(1);
    });
  });
});

describe('suite', () => {});
describe(`suite`, () => {});
