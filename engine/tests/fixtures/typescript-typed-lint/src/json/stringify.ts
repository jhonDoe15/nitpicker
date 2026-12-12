declare const id: bigint;
declare const big: 10n | 20n;
declare const map: Map<string, number>;
declare const set: Set<string>;
declare const weakMap: WeakMap<object, number>;
declare const weakSet: WeakSet<object>;
declare const readonlyMap: ReadonlyMap<string, number>;
declare const readonlySet: ReadonlySet<string>;
declare const pattern: RegExp;
declare const params: (string | bigint)[];
declare const row: { name: string; ids: bigint[] };
declare const pair: [string, RegExp];
declare const optional: { at?: bigint } | undefined;
declare const record: Record<string, Set<number>>;
declare const text: string;
declare const anything: any;
declare const unknownValue: unknown;
declare const date: Date;
declare const plain: { a: number; when: Date; tags: string[] };
class Money {
  constructor(readonly cents: bigint) {}
  toJSON() {
    return String(this.cents);
  }
}
declare const money: Money;
declare const moneys: Money[];
class Holder {
  items = new Map<string, number>();
}
declare const holder: Holder;
declare const replacer: (key: string, value: string) => string;
declare const other: { stringify(value: bigint): string };
declare function stringify(value: bigint): string;
declare const both: { first: RegExp; second: bigint };
declare const reversed: { second: bigint; first: RegExp };
declare const mixed: Map<string, number> | bigint;
declare const crossed: { name: string } & { ids: Set<string> };
declare const deep3: { a: { b: { c: bigint } } };
declare const deep4: { a: { b: { c: { d: bigint } } } };
declare const lists: bigint[][][];
declare const lists4: bigint[][][][];
declare const readonlyList: readonly RegExp[];
declare const numbered: { [index: number]: bigint; [key: string]: bigint | string };
declare const wide: {
  p01: number; p02: number; p03: number; p04: number; p05: number; p06: number; p07: number; p08: number;
  p09: number; p10: number; p11: number; p12: number; p13: number; p14: number; p15: number; p16: number;
  p17: number; p18: number; p19: number; p20: number; p21: number; p22: number; p23: number; p24: number;
  p25: number; p26: number; p27: number; p28: number; p29: number; p30: number; p31: bigint;
};
declare const thirty: {
  p01: number; p02: number; p03: number; p04: number; p05: number; p06: number; p07: number; p08: number;
  p09: number; p10: number; p11: number; p12: number; p13: number; p14: number; p15: number; p16: number;
  p17: number; p18: number; p19: number; p20: number; p21: number; p22: number; p23: number; p24: number;
  p25: number; p26: number; p27: number; p28: number; p29: number; p30: bigint;
};
interface Tree {
  value: number;
  children: Tree[];
  owner?: Tree;
}
declare const tree: Tree;
interface Chain {
  next: Chain;
  ids: Set<number>;
}
declare const chain: Chain;
declare const jsonHolder: { toJSON(): string; ids: bigint[] };
declare const optionalMap: Map<string, number> | undefined;
declare const fn: () => bigint;
declare const promised: Promise<bigint>;
declare const literal: 5n;
declare const enumLike: 'a' | 1 | true | null;
declare const tupleRest: [string, ...bigint[]];
declare const named: [key: string, value: RegExp];
function generic<T extends { id: bigint }>(value: T, free: T[]) {
  JSON.stringify(value);
  JSON.stringify(free);
}
function unbound<T>(value: T) {
  JSON.stringify(value);
}

JSON.stringify(text);
JSON.stringify([text, 1]);
JSON.stringify(plain);
JSON.stringify(date);
JSON.stringify(anything);
JSON.stringify(unknownValue);
JSON.stringify(String(id));
JSON.stringify([...map]);
JSON.stringify(Object.fromEntries(map));
JSON.stringify(money);
JSON.stringify(moneys);
JSON.stringify(row, (_, v) => (typeof v === 'bigint' ? `${v}n` : v));
JSON.stringify(map, replacer);
JSON.stringify(row, ['name']);
JSON.stringify(plain, null, 2).length;
stringify(id);
other.stringify(id);
JSON.stringify(id);
JSON.stringify(big);
JSON.stringify([text, params]);
JSON.stringify(map);
JSON.stringify(set);
JSON.stringify(weakMap);
JSON.stringify(weakSet);
JSON.stringify(readonlyMap);
JSON.stringify(readonlySet);
JSON.stringify(pattern);
JSON.stringify(row);
JSON.stringify(pair);
JSON.stringify(optional);
JSON.stringify(record);
JSON.stringify(holder);
JSON.stringify(row, null, 2);
JSON.stringify(row, undefined, 2);
JSON.stringify(row, /x/u);
JSON.stringify(row, void 0);
JSON.stringify({ key: pattern, n: 1 });
JSON.stringify(both);
JSON.stringify(reversed);
JSON.stringify(mixed);
JSON.stringify(crossed);
JSON.stringify(deep3);
JSON.stringify(deep4);
JSON.stringify(lists);
JSON.stringify(lists4);
JSON.stringify(readonlyList);
JSON.stringify(numbered);
JSON.stringify(wide);
JSON.stringify(thirty);
JSON.stringify(tree);
JSON.stringify(chain);
JSON.stringify(jsonHolder);
JSON.stringify(optionalMap);
JSON.stringify(fn);
JSON.stringify(promised);
JSON.stringify(literal);
JSON.stringify(enumLike);
JSON.stringify(tupleRest);
JSON.stringify(named);
JSON.stringify(...[id]);
JSON.stringify();
JSON['stringify'](id);
JSON?.stringify(id);
JSON.stringify?.(id);
(JSON.stringify)(id);
JSON.stringify(id as unknown as string);
JSON.stringify(id!);
JSON.stringify((id));
JSON.stringify({ id, nested: { set } });
JSON.stringify([[[[id]]]]);
JSON.stringify([[[id]]]);
JSON.stringify(new Map());
JSON.stringify(/x/u);
JSON.stringify(1n);
JSON.stringify(text ? id : text);
JSON.stringify(globalThis);
JSON.parse(text);
