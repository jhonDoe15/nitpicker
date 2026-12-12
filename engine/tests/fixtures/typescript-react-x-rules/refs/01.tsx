import { createRef, forwardRef, useMemo, useRef } from 'react';

declare function doSomething(value: unknown): void;
declare function mergeRefs(...refs: unknown[]): unknown;
declare const items: number[];
declare class Thing {}

export function First(props: { render(value: unknown): void }) {
  const ref = useRef<number | null>(null);
  const value = ref.current;
  ref.current = 1;
  if (ref.current === null) {
    ref.current = new Thing() as never;
  }
  if (ref.current == null) {
    ref.current = 2;
  }
  const box = useRef<number | null>(0);
  if (box.current !== null) {
    return null;
  }
  box.current = 3;
  const read = () => ref.current;
  const x = read();
  const handler = () => ref.current;
  items.map(() => box.current);
  useMemo(() => box.current, []);
  doSomething(ref);
  mergeRefs(ref, box);
  const combine = mergeRefs;
  combine(ref);
  props.render(ref);
  return (
    <div ref={ref} onClick={handler}>
      {ref.current}
      {value}
      {x}
    </div>
  );
}

function useThing(obj: { a: number }) {
  const r = useRef<{ x: number }>({ x: 1 });
  r.current.x = 2;
  ({ a: r.current } = obj as never);
  if (!(r.current != undefined)) {
    r.current = { x: 3 };
  }
  return r.current;
}

export const Second = forwardRef<HTMLDivElement, { someRef: { current: number } }>((props, forwarded) => {
  const elRef = createRef<HTMLDivElement>();
  const other = forwarded;
  return (
    <div ref={forwarded}>
      {elRef.current}
      {props.someRef.current}
      {String(other)}
    </div>
  );
});

export function Third() {
  const holder: { cb?: () => unknown } = {};
  const holderRef = useRef(0);
  holder.cb = () => holderRef.current;
  holder.cb();
  const tag = (strings: TemplateStringsArray, ...values: unknown[]) => values;
  tag`${holderRef}`;
  return <div />;
}

export { useThing };
