import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const channel = new BroadcastChannel("auth"); channel.onmessage = onMessage; }, []);
  return <div />;
}