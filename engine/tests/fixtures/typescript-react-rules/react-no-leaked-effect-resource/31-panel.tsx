import { useEffect, useLayoutEffect, useRef } from 'react';
import ReactDOM from 'react-dom';
ReactDOM.render(<Panel />, document.body);
export function Panel({ url, onMessage, node }) {
  const socketRef = useRef(null);
  useEffect(() => { const socket = new WebSocket(url); socket.onmessage = onMessage; }, []);
  return <div />;
}