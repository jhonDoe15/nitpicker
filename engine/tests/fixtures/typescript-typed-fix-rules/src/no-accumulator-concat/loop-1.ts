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
export async function f0(xs: Row[], existing: string[]) {
  let rows: string[] = [];
  let more = true;
  do {
    const page = await load();
    rows = rows.concat(page);
  } while (more);
  return rows;
}
export async function f1(xs: Row[], existing: string[]) {
  let out: { json: unknown }[] = [];
  for (const x of xs) {
    out = out.concat({ json: { id: x.id } });
  }
  return out;
}
export async function f2(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out.push(x.id);
    out = out.concat(x.tags);
  }
  return out;
}
export async function f3(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat([x.id, x.one]);
  }
  return out;
}
export async function f4(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.one);
  }
  return out;
}
export async function f5(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat('-');
  }
  return out;
}
export async function f6(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
  }
  return out;
}
export async function f7(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags.filter(Boolean));
  }
  return out;
}
export async function f8(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(pick(x.tags) ?? []);
  }
  return out;
}
export async function f9(xs: Row[], existing: string[]) {
  const item = 1;
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
    use(item);
  }
  return out;
}
export async function f10(xs: Row[], existing: string[]) {
  let out: { a: number }[] = [];
  for (const x of xs) {
    out = out.concat(x.box);
  }
  return out;
}
export async function f11(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) out = out.concat(x.tags);
  return out;
}
export async function f12(xs: Row[], existing: string[]) {
  let out: string[] = [];
  let i = 0;
  while (i < xs.length) {
    out = out.concat(xs[i++].tags);
  }
  return out;
}
export async function f13(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(String(out.length));
  }
  return out;
}
export async function f14(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
  }
  history.push(out);
  return out;
}
export async function f15(xs: Row[], existing: string[]) {
  let merged = existing;
  for (const x of xs) {
    merged = merged.concat(x.tags);
  }
  return merged;
}
export async function f16(xs: Row[], existing: string[]) {
  let merged = existing.slice();
  for (const x of xs) {
    merged = merged.concat(x.tags);
  }
  return merged;
}
export async function f17(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(out);
  }
  return out;
}
export async function f18(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(out.slice(1));
  }
  return out;
}
export async function f19(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out.push(out);
    out = out.concat(x.tags);
  }
  return out;
}
export async function f20(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
    history.push(out);
  }
  return out;
}
export async function f21(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
    use(out);
  }
  return out;
}
export async function f22(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
    if (x.n) return out;
  }
  return out;
}
export async function f23(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
    setTimeout(() => use(out), 0);
  }
  return out;
}
export async function f24(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
    const alias = out;
    use(alias);
  }
  return out;
}
export async function f25(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
    out.sort();
  }
  return out;
}
export async function f26(xs: Row[], existing: string[]) {
  let out: string[] = [];
  for (const x of xs) {
    out = out.concat(x.tags);
  }
  const done = () => out;
  return done;
}
