import { useEffect } from 'react';

export function Panel({ items }: { items: string[] }) {
  const timer = useTimeout();
  const api = useApi();
  useEffect(() => () => api.clear(), [api]);
  const onEnter = () => {
    timer.clear();
    timer.start(100, () => undefined);
  };
  const onLeave = () => {
    api.cancel();
    items.push('x');
  };
  return <button type="button" onMouseEnter={onEnter} onMouseLeave={onLeave} />;
}

export function Bad({ items }: { items: string[] }) {
  items.push('x');
  return null;
}
