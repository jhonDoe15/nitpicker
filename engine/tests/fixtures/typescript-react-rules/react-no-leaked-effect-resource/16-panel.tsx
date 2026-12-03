import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const id = navigator.geolocation.watchPosition(onMessage); return () => { navigator.geolocation.clearWatch(id); }; }, []);
  return <div />;
}