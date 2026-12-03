import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const worker = new Worker(url); worker.postMessage(1); worker.onmessage = onMessage; }, [url]);
  return <div />;
}