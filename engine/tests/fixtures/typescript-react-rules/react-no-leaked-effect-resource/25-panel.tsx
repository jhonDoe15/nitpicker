import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  function attach() { const socket = new WebSocket(url); socket.onmessage = onMessage; }
  return <div />;
}