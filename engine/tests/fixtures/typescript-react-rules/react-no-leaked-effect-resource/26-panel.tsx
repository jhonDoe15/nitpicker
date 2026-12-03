import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useOther(() => { const socket = new WebSocket(url); socket.onmessage = onMessage; }, [url]);
  return <div />;
}