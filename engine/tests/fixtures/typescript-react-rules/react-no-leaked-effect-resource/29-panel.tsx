import { useEffect, useLayoutEffect, useRef } from 'react';
import { createRoot } from 'react-dom/client';
createRoot(document.body).render(<Panel />);
export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const socket = new WebSocket(url); socket.onmessage = onMessage; }, []);
  return <div />;
}