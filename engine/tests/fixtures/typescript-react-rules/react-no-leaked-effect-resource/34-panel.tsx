import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const socket = new WebSocket(url); socket.onmessage = onMessage; return () => { onMessage(null); }; }, [url]);
  return <div />;
}