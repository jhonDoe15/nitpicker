import { useEffect, useLayoutEffect, useRef } from 'react';
import { hydrateRoot } from 'react-dom/client';
hydrateRoot(document.body, <Panel />);
export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const socket = new WebSocket(url); socket.onmessage = onMessage; }, []);
  return <div />;
}