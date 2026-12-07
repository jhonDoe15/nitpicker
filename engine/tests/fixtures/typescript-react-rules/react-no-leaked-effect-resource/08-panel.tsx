import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const worker = new SharedWorker(url); return () => { worker.port.close(); }; }, [url]);
  return <div />;
}