import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const observer = new MutationObserver(onMessage); observer.observe(node); return () => observer.disconnect(); }, [node]);
  return <div />;
}