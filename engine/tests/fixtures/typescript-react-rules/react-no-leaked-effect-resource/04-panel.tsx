import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { socketRef.current = new WebSocket(url); }, [url]);
  return <div />;
}