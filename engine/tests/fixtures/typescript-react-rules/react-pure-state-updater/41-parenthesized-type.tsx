import { useState, useReducer } from 'react';
export function App() {
  const [n, setN] = useState<(number[])>();
  setN((a) => { a.push(1); return a });
}
