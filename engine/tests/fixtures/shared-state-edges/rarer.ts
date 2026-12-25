const nested = { list: [] as string[] };
const patched = [] as string[]; // shared
const flags = new Map<string, boolean>() satisfies object; // shared
const trimmed = new Set<string>()!;
const sized = new Array(); // shared
const merged = {}; // shared
const counted = { total: 0 }; // shared
const popped = [];
const cut = [];
const other = new WeakMap();

function fill(value: string) {
  sized.push(value);
}

const add = (value: string) => {
  nested.list.push(value);
  nested.list.length = 0;
};

beforeEach(() => {
  trimmed.clear();
  while (popped.length > 0) popped.pop();
  cut.splice(0);
});

it('changes', () => {
  patched.push('a');
  flags.set('a', true);
  trimmed.add('a');
  fill('a');
  Object.assign(merged, { a: 1 });
  counted.total += 1;
  popped.push('a');
  cut.push('a');
  other.set(counted, 1);
});

it('reads', () => {
  expect(patched).toEqual(['a']);
  expect(flags.get('a')).toBe(true);
  expect(trimmed.has('a')).toBe(true);
  expect(sized).toHaveLength(1);
  expect(merged).toEqual({ a: 1 });
  expect(counted.total).toBe(1);
  expect(popped).toHaveLength(1);
  expect(cut).toHaveLength(1);
});

declare const ambient: number;
const stubbed: string[] = [];
const deep: string[] = [];
const keyed = new Map<string, string>(); // shared

vi.mock('./stubbed', () => ({ all: () => stubbed }));

export default function () {
  deep.push('z');
}

const one = () => two();
const two = () => three();
const three = () => four();
const four = () => five();
const five = () => six();
const six = () => deep.push('a');

function remember(key: string) {
  if (keyed[method](key)) return;
  keyed.set(key, key);
}

it('changes the rest', () => {
  stubbed.push('a');
  one();
  remember('a');
});

it('reads the rest', () => {
  expect(stubbed).toEqual(['a']);
  expect(deep).toEqual(['a']);
  expect(keyed.get('a')).toBe('a');
});
