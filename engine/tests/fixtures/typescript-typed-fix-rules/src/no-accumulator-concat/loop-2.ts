type Row = {
  id: string;
  n: number;
  tags: string[];
  one: string;
  box: { a: number };
  maybe?: string[];
  mixed: string | string[];
  anything: any;
  bytes: Uint8Array;
  holes: (string | undefined)[];
  spreadable: { [Symbol.isConcatSpreadable]: boolean; length: number };
};
declare const history: unknown[][];
declare function use(value: unknown): void;
declare function pick<T>(value: T): T;
declare function load(): Promise<string[]>;
export async function f27(xs: Row[], existing: string[]) {
  const alias = existing;
  let out: string[] = existing;
  for (const x of xs) {
    out = out.concat(x.tags);
  }
  return alias;
}
export async function f28(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
  }
  out = [];
  return out;
}
export async function f29(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
    if (x.n) out = [];
  }
  return out;
}
export async function f30(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    const next = (out = out.concat(x.tags));
    use(next);
  }
  return out;
}
export async function f31(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    if ((out = out.concat(x.tags)).length > 5) break;
  }
  return out;
}
export async function f32(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags, x.id);
  }
  return out;
}
export async function f33(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(...x.tags);
  }
  return out;
}
export async function f34(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat();
  }
  return out;
}
export async function f35(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat([]);
  }
  return out;
}
export async function f36(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat([...x.tags, x.id]);
  }
  return out;
}
export async function f37(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.mixed);
  }
  return out;
}
export async function f38(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.anything);
  }
  return out;
}
export async function f39(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.maybe);
  }
  return out;
}
export async function f40(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.bytes);
  }
  return out;
}
export async function f41(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.spreadable);
  }
  return out;
}
export async function f42(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.holes);
  }
  return out;
}
export async function f43(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat({ [Symbol.isConcatSpreadable]: true, length: 1, 0: x.id });
  }
  return out;
}
export async function f44(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat({ [x.id]: 1 });
  }
  return out;
}
export async function f45(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat({ ...x.box });
  }
  return out;
}
export async function f46(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat({ a: 1, ['b']: 2 });
  }
  return out;
}
export async function f47(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(arguments);
  }
  return out;
}
export async function f48(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags /* why */);
  }
  return out;
}
export async function f49(xs: Row[], existing: string[]) {
  let out: string[] = [];
  xs.forEach((x) => {
    out = out.concat(x.tags);
  });
  return out;
}
export async function f50(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
  }
  return () => out;
}
export async function f51(xs: Row[], existing: string[]) {
  let out: readonly string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
  }
  return out;
}
export async function f52(xs: Row[], existing: string[]) {
  let out: string[] = [], other = 1;
  for (const x of xs) {
    out = out.concat(x.tags);
  }
  return [out, other];
}
