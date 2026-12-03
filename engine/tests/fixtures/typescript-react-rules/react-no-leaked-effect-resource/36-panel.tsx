import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { new MutationObserver(onMessage).observe(node, { childList: true }); }, [node]);
  return <div />;
}