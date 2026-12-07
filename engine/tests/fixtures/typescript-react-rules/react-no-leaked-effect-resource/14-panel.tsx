import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const socket = new WebSocket(url); const key = "close"; return () => socket[key](); }, [url]);
  return <div />;
}