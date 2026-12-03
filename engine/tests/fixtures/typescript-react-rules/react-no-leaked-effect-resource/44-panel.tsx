import { useEffect, useLayoutEffect, useRef } from 'react';

export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { navigator.geolocation?.watchPosition(onMessage); }, []);
  return <div />;
}