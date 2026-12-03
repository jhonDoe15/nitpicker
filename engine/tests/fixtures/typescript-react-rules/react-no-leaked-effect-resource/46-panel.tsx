import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const tick = () => { onMessage(performance.now()); requestAnimationFrame(tick); }; requestAnimationFrame(tick); }, []);
  return <div />;
}