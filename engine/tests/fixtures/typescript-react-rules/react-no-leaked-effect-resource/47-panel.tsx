import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { function tick() { onMessage(1); window.requestAnimationFrame(tick); } tick(); return () => { onMessage(null); }; }, []);
  return <div />;
}