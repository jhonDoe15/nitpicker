import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const connect = () => { const socket = new WebSocket(url); socket.onmessage = onMessage; }; connect(); }, [url]);
  return <div />;
}