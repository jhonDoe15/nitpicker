import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { button.onclick = () => { const channel = new BroadcastChannel("auth"); channel.postMessage("out"); }; }, []);
  return <div />;
}