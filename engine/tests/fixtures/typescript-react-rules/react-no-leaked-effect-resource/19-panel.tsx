import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const frame = requestAnimationFrame(() => { onMessage(1); }); return () => cancelAnimationFrame(frame); }, []);
  return <div />;
}