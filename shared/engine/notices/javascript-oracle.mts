import { AsyncLocalStorage } from 'node:async_hooks';

type Oracle = AsyncLocalStorage<true>;

const ORACLE_KEY = Symbol.for('nitpicker.javascript-oracle');

function isOracle(value: unknown): value is Oracle {
  return value instanceof AsyncLocalStorage;
}

function sharedOracle(): Oracle {
  const known: unknown = Reflect.get(globalThis, ORACLE_KEY);
  if (isOracle(known)) {
    return known;
  }
  const created: Oracle = new AsyncLocalStorage();
  Reflect.set(globalThis, ORACLE_KEY, created);
  return created;
}

const oracle = sharedOracle();

export function withJavascriptOracle<Value>(run: () => Value): Value {
  return oracle.run(true, run);
}

export function javascriptOracle(): boolean {
  return oracle.getStore() === true;
}
