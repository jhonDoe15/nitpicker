import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';

export function Search({ query, onResult }: { query: string; onResult: (items: string[]) => void }) {
  const [items, setItems] = useState<string[]>([]);
  const [page, setPage] = useState(0);
  const timer = useRef<number>(0);
  const options = { query, page };
  useEffect(() => {
    fetchItems(query, page).then(setItems);
  }, []);
  useEffect(() => {
    onResult(items);
  }, [items, onResult, page, page]);
  const total = useMemo(() => items.length + page, [items]);
  const next = useCallback(() => setPage(page + 1), [page, timer.current]);
  useEffect(() => {
    timer.current = window.setTimeout(() => setItems([]));
    return () => window.clearTimeout(timer.current);
  }, [options]);
  useEffect(async () => {
    await fetchItems(query, 0);
  }, [query]);
  React.useLayoutEffect(() => {
    setPage(1);
  });
  return [total, next];
}

declare function fetchItems(query: string, page: number): Promise<string[]>;
