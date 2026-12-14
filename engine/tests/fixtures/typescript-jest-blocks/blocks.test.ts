expect(1).toBe(1);
const check = () => expect(10).toBe(10);
describe('suite', () => {
  expect(2).toBe(2);
  beforeEach(() => {
    expect.hasAssertions();
  });
  it('works', () => {
    expect(3).toBe(3);
    const promise = Promise.resolve(4);
    promise.then((value) => {
      expect(value).toBe(4);
    });
  });
  it('returns', () => {
    return Promise.resolve(5).then((value) => {
      expect(value).toBe(5);
    });
  });
  it('awaits later', async () => {
    const pending = Promise.resolve(6).then((value) => {
      expect(value).toBe(6);
    });
    await pending;
  });
  it('never awaits', () => {
    const lost = Promise.resolve(7).then((value) => {
      expect(value).toBe(7);
    });
  });
  it('reassigns', () => {
    let chained;
    chained = Promise.resolve(11).then((value) => {
      expect(value).toBe(11);
    });
  });
  it('done', (done) => {
    Promise.resolve(8).then((value) => {
      expect(value).toBe(8);
      done();
    });
  });
  function helper() {
    expect(9).toBe(9);
  }
});
describe('', () => {});
describe(' padded', () => {});
it('it works', () => {});
test(name, () => {});
test('a ' + name, () => {});
test(`template ${name}`, () => {});
describe.each([1])('case %x', (n) => {});
describe('no callback');
describe('not a function', 1);
describe('async', async () => {});
describe('params', (x) => {});
describe('returns', () => {
  return;
});
describe('expression', () => it('x', () => {}));
describe();
