import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const tick = () => { onMessage(1); requestAnimationFrame(tick); }; tick(); tick(); }, []);
  return <div />;
}