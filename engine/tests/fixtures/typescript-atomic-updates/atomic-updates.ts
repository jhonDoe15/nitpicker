let total = 0;
const cache: Record<string, number> = {};
declare function load(key?: string): Promise<number>;
declare const items: string[];

export async function addTotal(amount: Promise<number>) {
  total += await amount;
}

export async function addAfterRead() {
  const before = total;
  await load();
  total = before + 1;
}

export async function fillCache(key: string) {
  cache[key] = cache[key] ?? (await load(key));
}

export async function fillOther(key: string) {
  cache.other = await load(key);
}

export async function localOnly() {
  let count = 0;
  count += await load();
  return count;
}

export async function escapes() {
  let count = 0;
  const read = () => count;
  count += await load();
  return read;
}

export function* generator() {
  let seen = total;
  seen += yield;
  total += yield seen;
}

export async function looped() {
  for (const item of items) {
    total = total + (await load(item));
  }
}

export async function branches(flag: boolean) {
  if (flag) {
    total += 1;
  } else {
    await load();
  }
  total = total + 1;
}

export async function forOfHead() {
  for (total of await Promise.all([load()])) {
    void total;
  }
}

export async function destructured() {
  [total] = [total + (await load())];
  ({ value: cache.value } = { value: (cache.value ?? 0) + (await load()) });
}

export async function viaLocal() {
  const current = cache.count;
  const next = current + (await load());
  cache.count = next;
}

export async function viaPatterns() {
  const { count = 0 } = cache;
  cache.count = count + (await load());
}

export async function logical() {
  total ||= await load();
  cache.value ??= await load();
}

export async function nested() {
  const inner = async () => {
    total = total + (await load());
  };
  await inner();
}

export class Store {
  value = 0;
  refresh = async () => {
    this.value = this.value + (await load());
  };
  static {
    total = 1;
  }
}

export async function parameterObject(store: { count: number }) {
  store.count = store.count + (await load());
}

export async function tryFinally() {
  try {
    total = total + (await load());
  } finally {
    total += 1;
  }
}

export async function switchDefault(kind: number) {
  const before = total;
  switch (kind) {
    default:
      await load();
    case 1:
      total = before + 1;
  }
}

export async function withNonNull() {
  total! = total + (await load());
  (total as number) = total + (await load());
}

export async function withProcess() {
  globalThis.name = globalThis.name + (await load());
}
