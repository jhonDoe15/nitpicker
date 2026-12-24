import { useCallback, useMemo, useState } from 'react';
import { fromEntries } from './build';

export function useFilters() {
  const [status] = useState('open');
  return { status, archived: false };
}

export const useQueryObject = () => fromEntries(new URLSearchParams(location.search).entries());

export function useStableFilters() {
  const [status] = useState('open');
  return useMemo(() => ({ status }), [status]);
}

export function useActions() {
  const [count, setCount] = useState(0);
  const reset = useCallback(() => setCount(0), []);
  const add = () => setCount(count + 1);
  return { count, reset, add };
}
