import { useEffect, useLayoutEffect, useRef } from 'react';
import { AppRegistry } from 'react-native';
AppRegistry.registerComponent('app', () => Panel);
export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const socket = new WebSocket(url); socket.onmessage = onMessage; }, []);
  return <div />;
}