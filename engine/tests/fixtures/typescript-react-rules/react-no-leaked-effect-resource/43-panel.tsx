import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const observer = new globalThis.ReportingObserver(onMessage); observer.observe(); }, []);
  return <div />;
}