import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useLayoutEffect(() => { const source = new window.EventSource(url); source.addEventListener("message", onMessage); }, [url]);
  return <div />;
}