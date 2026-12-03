import { useEffect, useLayoutEffect, useRef } from 'react';
import { WebSocket } from './fake-socket';
export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const socket = new WebSocket(url); socket.onmessage = onMessage; }, [url]);
  return <div />;
}