import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { let active = true; const tick = () => { if (!active) { return; } onMessage(1); requestAnimationFrame(tick); }; tick(); return () => { active = false; }; }, []);
  return <div />;
}