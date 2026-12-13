const M = Math;
const { random } = Math;
const { random: pick } = M;
const now = Date.now;
const W = window;

export function Clock({ items, foo }: { items: string[]; foo: { Math: { random(): number } } }) {
  const a = Math.random();
  const b = Date.now();
  const c = new Date();
  const d = new Date(1);
  const e = random();
  const f = pick();
  const g = now();
  const h = window.Math.random();
  const i = foo.Math.random();
  const j = setTimeout(() => {}, 1);
  const k = new WebSocket('ws://x');
  const l = crypto.randomUUID();
  const m = window.localStorage.getItem('x');
  const n = performance.now();
  const o = W.fetch('x');
  const p = globalThis.fetch('x');
  const q = Math.floor(2.5);
  const s = new ResizeObserver(() => {});
  const t = (Math as any).random();
  const u = Math?.random();
  return (
    <div key={Math.random()} data-x={Math.random()} onClick={() => Math.random()}>
      {items.map((item) => (
        <i key={item}>{Date.now()}</i>
      ))}
      {[a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, s, t, u].length}
    </div>
  );
}

function useRandom() {
  return Math.random();
}

function helper() {
  return Math.random();
}

export const Arrow = () => <b>{Math.random()}</b>;

export function Shadowed({ Math }: { Math: { random(): number } }) {
  return <b>{Math.random()}</b>;
}

export function Elements() {
  const node = document.createElement('div');
  const local = { random: () => 1 };
  return <b>{local.random()}{String(node)}{alert('x')}</b>;
}

export { useRandom, helper };

export function Templated() {
  const { [`random`]: chance } = Math;
  return <b>{chance()}</b>;
}
