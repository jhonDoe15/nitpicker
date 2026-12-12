let mockUser = { id: 'u1' };
jest.mock('./session', () => ({ useUser: () => mockUser }));

let store = createStore();
beforeEach(() => {
  store = createStore();
});

describe('cart', () => {
  let items = [];
  afterEach(() => {
    items = [];
  });
  let seen = [];
  let counter = 0;
  beforeAll(() => {
    counter = 0;
  });
  it('adds', () => {
    items.push(1);
    seen.push(1);
    counter += 1;
  });
});

let runs = 0;
beforeEach(() => {
  runs += 1;
});

let listed = [];
jest.mock('./list', () => ({ listed: 1, all: other.listed }));
