import { useMemo, useState } from 'react';

export default function Board(props: { cells: number[][]; meta: Record<string, number> }) {
  const { cells } = props;
  cells[0][0] = 1;
  props.meta.size = 2;
  const [grid, setGrid] = useState<number[][]>([]);
  for (const row of grid) {
    row.push(1);
  }
  const next = { ...props };
  next.meta.size = 3;
  next.extra = 1;
  const copy = grid;
  copy.splice(0, 1);
  let total = 0;
  const memo = useMemo(() => {
    total++;
    return total;
  }, []);
  const map = new Map<string, number>();
  map.set('a', 1);
  setGrid([]);
  return <div data-total={memo}>{total}</div>;
}

export function Outer() {
  const items: number[] = [];
  function Inner() {
    items.push(1);
    return <i />;
  }
  return <Inner />;
}
