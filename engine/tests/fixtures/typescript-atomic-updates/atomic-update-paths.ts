let shared = 0;
const state: { count: number; items: number[]; nested: { value: number } } = { count: 0, items: [], nested: { value: 0 } };
declare function load(key?: unknown): Promise<number>;
declare function check(): boolean;

export async function caught() {
  try {
    shared = shared + 1;
    await load();
  } catch {
    shared = shared + 1;
  }
}

export async function labeled() {
  const before = shared;
  block: {
    if (check()) break block;
    await load();
  }
  shared = before;
}

export async function doWhile() {
  do {
    shared += await load();
  } while (check());
}

export async function optionalChains(value?: { next?: () => Promise<number> }) {
  const read = shared;
  await value?.next?.();
  shared = read + 1;
}

export async function conditional() {
  shared = check() ? shared + (await load()) : 0;
  state.count = check() && state.count > 0 ? await load() : state.count;
}

export async function* delegated() {
  const read = shared;
  yield* [1, 2];
  shared = read;
}

export async function forIn() {
  for (const key in state) {
    state.count = state.count + (await load(key));
  }
}

export async function defaults(value = shared, other = (shared, load())) {
  await other;
  shared = value;
}

export async function typeRead() {
  let counter = 0;
  const describe = (): typeof counter => 0;
  void describe;
  counter = counter + (await load());
}

export async function computedKeys(index: number) {
  state.items[index] = state.items[index] + (await load());
  state.items[0] = state.items[1] + (await load());
  state.nested['value'] = state.nested.value + (await load());
}

export async function templates() {
  shared = Number(`${shared}${await load()}`);
}

export async function sequences() {
  (shared = shared + 1), await load(), (shared = shared + 1);
}

export async function throwsFirst() {
  const read = shared;
  if (check()) {
    throw new Error(String(await load()));
  }
  shared = read;
}

export async function switches(kind: number) {
  const read = shared;
  switch (kind) {
    case 1:
      await load();
      break;
    case 2:
      return;
    default:
  }
  shared = read;
}

export async function whileLoop() {
  while (check()) {
    const read = shared;
    await load();
    shared = read;
  }
}

export async function forLoop() {
  for (let index = 0; index < 3; index += 1) {
    shared = shared + (await load(index));
  }
}

export async function aliasChain() {
  const view = state.nested;
  const copy = view;
  copy.value = view.value + (await load());
}

export async function spreads() {
  const { count, ...rest } = state;
  rest.nested = { ...rest.nested, value: count + (await load()) };
}

export class Holder {
  static total = 0;
  total = 0;
  async add() {
    this.total = this.total + (await load());
    Holder.total = Holder.total + (await load());
  }
  get value() {
    return this.total;
  }
}

export const arrow = async () => {
  shared = shared + (await load());
};

export const expression = async function named() {
  shared = shared + (await load());
};
