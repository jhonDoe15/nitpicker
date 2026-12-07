import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const socket = new Connection(url); socket.onmessage = onMessage; }, [url]);
  return <div />;
}