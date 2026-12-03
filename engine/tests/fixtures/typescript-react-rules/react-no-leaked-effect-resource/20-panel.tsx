import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { requestAnimationFrame(() => { onMessage(1); }); }, []);
  return <div />;
}