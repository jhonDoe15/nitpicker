import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const worker = new Worker(url); worker.onmessage = () => { worker.terminate(); }; }, [url]);
  return <div />;
}