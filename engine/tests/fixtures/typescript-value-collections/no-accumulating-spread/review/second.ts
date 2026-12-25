import _ from 'lodash';
export namespace K0 {
  export function f(xs: X[]) {
    let out: X[] = [];
    xs.forEach((x) => {
      if (x.kind === 'text') {
        out = [...out, x];
      }
    });
    return out;
  }
}
export namespace K1 {
  export function f(st: S, xs: X[]) {
    for (const x of xs) {
      if (x.kind === 'text') {
        st.items = [...st.items, x];
      }
    }
  }
}
export namespace K2 {
  export function f(xs: X[]) {
    let out: any = {};
    xs.forEach((x) => {
      if (x.kind === 'text') {
        out = { ...out, [x.id]: x };
      }
    });
    return out;
  }
}
export namespace K3 {
  export function f(o: S, names: string[]) {
    for (const name of names) {
      if (name === 'content') {
        o.last = { ...o.last, content: name };
      }
    }
  }
}
export namespace K4 {
  export function f(s: any) {
    let buf = Buffer.alloc(0);
    s.on('data', (c: Buffer) => {
      buf = Buffer.concat([buf, c]);
    });
    s.on('end', () => done(buf));
  }
}
export namespace K5 {
  export async function f(s: AsyncIterable<Buffer>) {
    let buf = Buffer.alloc(0);
    for await (const c of s) {
      if (buf.length > 0) log('more');
      buf = Buffer.concat([buf, c]);
    }
    return buf;
  }
}
export namespace K6 {
  export class P {
    buf: Buffer;
    constructor(s: any) {
      this.buf = Buffer.alloc(0);
      s.on('data', (c: Buffer) => {
        this.buf = Buffer.concat([this.buf, c]);
      });
      s.on('end', () => this.done(this.buf));
    }
    done(b: Buffer) {}
  }
}
export namespace K7 {
  export async function f(s: AsyncIterable<Buffer>) {
    let buf = Buffer.alloc(0);
    for await (const c of s) {
      buf = Buffer.concat([buf, c]);
      if (buf.length > 10_000_000) throw new Error('big');
    }
    return buf;
  }
}
export namespace K8 {
  export class P {
    buf = Buffer.alloc(0);
    constructor(s: any) {
      s.on('data', (c: Buffer) => {
        this.buf = Buffer.concat([this.buf, c]);
        this.read();
      });
    }
    read() {
      this.buf = this.buf.subarray(4);
    }
  }
}
export namespace K9 {
  export function f(s: any) {
    let buf = Buffer.alloc(0);
    s.on('data', (c: Buffer) => {
      buf = Buffer.concat([buf, c]);
    });
    s.on('end', () => done(buf));
  }
  export function g(s: any) {
    let buf = Buffer.alloc(0);
    s.on('data', (c: Buffer) => {
      buf = Buffer.concat([buf, c]);
      buf = cut(buf);
    });
  }
}
export namespace K10 {
  export async function f(s: AsyncIterable<Buffer>) {
    let buf = Buffer.alloc(0);
    for await (const c of s) {
      buf = Buffer.concat([buf, c]);
      if (buf.length >= 24) break;
    }
    return buf;
  }
}
export namespace K11 {
  const add = (o: any, x: X) => ({ ...o, [x.id]: x });
  export function f(xs: X[]) {
    let o = {};
    for (const x of xs) o = add(o, x);
    return o;
  }
}
export namespace K12 {
  const fix = (o: any, k: string) => ({ ...o, [k]: norm(o[k]) });
  export function f(ks: string[], o: any) {
    for (const k of ks) o = fix(o, k);
    return o;
  }
}
export namespace K13 {
  const by = (o: any, x: X) => ({ ...o, [x.id]: [...(o[x.id] ?? []), x] });
  export const f = (xs: X[]) => xs.reduce(by, {});
}
export namespace K14 {
  export const f = (xs: X[]) =>
    xs.reduce((o: any, x) => ({ ...o, [x.id]: [...(o[x.id] ?? []), x] }), {});
}
export namespace K15 {
  export function f(st: S, xs: X[]) {
    for (const x of xs) {
      st.items = [...st.items, x];
      if (st.items.length > max) warn();
    }
  }
}
export namespace K16 {
  export class A {
    items: X[] = [];
    f(xs: X[]) {
      for (const x of xs) {
        this.items = [...this.items, x];
        if (this.items.length > 9) this.flush();
      }
    }
    flush() {
      send(this.items);
      this.items = [];
    }
  }
}
export namespace K17 {
  export class A {
    items: X[] = [];
    f(xs: X[]) {
      for (const x of xs) {
        this.items = [...this.items, x];
        this.show();
      }
    }
    show() {
      send(this.items);
    }
  }
}
export namespace K18 {
  export function f(st: S, xs: X[]) {
    for (const x of xs) {
      st.items = [...st.items, x];
      log.push(st.items.length);
    }
  }
}
export namespace K19 {
  export function f(st: S, xs: X[]) {
    for (const x of xs) {
      if (x.ok) {
        st.items = [...st.items, x];
        return;
      }
    }
  }
}
export namespace K20 {
  export function f(st: S, xs: X[]) {
    xs.forEach((x) => {
      if (x.ok) {
        st.items = [...st.items, x];
        return;
      }
      other(x);
    });
  }
}
export namespace K21 {
  export function f(st: S) {
    for (let i = 0; i < 100000; i++) {
      st.items = [...st.items, i];
    }
  }
}
export namespace K22 {
  export function f(xs: X[]) {
    let m = new Map();
    for (const x of xs) {
      const n = new Map(m);
      n.set(x.id, x);
      m = n;
    }
    return m;
  }
}
export namespace K23 {
  export function f(r: S, xs: X[]) {
    for (const x of xs) {
      if (typeof x === 'object') {
        r.json = { ...r.json, [x.id]: x };
      }
    }
  }
}
export namespace K24 {
  export function f(xs: X[]) {
    let all: S[] = [];
    return Promise.all(
      xs.map((x) => {
        return (async () => {
          const y = await load(x);
          all = [...all, y];
        })();
      }),
    );
  }
}
export namespace K25 {
  export function f(v: S, rows: R[]) {
    for (const row of rows) {
      for (const run of row.runs) {
        if (run.on) v.last = { ...v.last, [row.id]: run.key };
      }
    }
  }
}
export namespace K26 {
  export function f(xs: X[]) {
    const m: any = {};
    for (const x of xs) m[x.id] = x;
    return Object.keys(m).reduce((o, k) => ({ ...o, [k]: use(m[k]) }), {});
  }
}
export namespace K27 {
  export function f(s: any, first: string) {
    let buf: Buffer;
    buf = Buffer.from(first);
    s.on('data', (c: Buffer) => {
      buf = Buffer.concat([buf, c]);
    });
    s.on('end', () => done(buf));
  }
}
export namespace K28 {
  export function f(v: S, id: string, rows: R[]) {
    for (const row of rows) {
      v.last = { ...v.last, [id]: row.key };
    }
  }
}
export namespace K29 {
  export function f(t: S, d: string, xs: X[]) {
    xs.forEach((x) => {
      const p = d + x.name;
      t.files = { ...t.files, [p]: undefined, ...x.more };
    });
  }
}
export namespace K30 {
  export function f(t: S, d: string, xs: any) {
    _.map(xs, (v: X, name) => {
      const p = d + name;
      t.files = { ...t.files, [p]: undefined, ...v.more };
    });
  }
}
export namespace K31 {
  export function f(t: S, xs: X[]) {
    for (const x of xs)
      x.runs.forEach((r) => {
        t.last = { ...t.last, [x.id]: r.key };
      });
  }
}
export namespace K32 {
  export class P {
    buf = Buffer.alloc(0);
    constructor(s: any) {
      s.on('data', (c: Buffer) => {
        this.buf = Buffer.concat([this.buf, c]);
      });
    }
  }
}
export namespace K33 {
  const put = (o: any, k: string): any => {
    const c = o[k];
    return { ...o, [k]: norm(c) };
  };
  export function f(ks: string[], o: any) {
    for (const k of ks) o = put(o, k);
    return o;
  }
}
export namespace K34 {
  export function f(t: S, xs: X[]) {
    xs.forEach((x) => {
      const p = x.name;
      if (x.leaf) {
        t.files[p] = x;
      } else {
        t.files = { ...t.files, [p]: undefined, ...x.more };
      }
    });
  }
}
export namespace K35 {
  export function f(t: S, xs: X[]) {
    xs.forEach((x) => {
      const p = x.name;
      if (typeof x === 'string') {
        note(p);
      } else {
        t.files = { ...t.files, [p]: undefined, ...x.more };
      }
    });
  }
}
export namespace K36 {
  export class A {
    diff(xs: X[]) {
      const t: any = { files: {} };
      xs.forEach((x) => {
        const p = x.name;
        const s = this.diff(x.more);
        t.files = { ...t.files, [p]: undefined, ...s.files };
      });
      return t;
    }
  }
}
