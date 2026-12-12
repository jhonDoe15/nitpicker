import { useState, useReducer } from 'react';
export function App() {
  const [n, setN] = useState<number[]>([]);
  setN((p) => { (p as any as T) = 1; p.push(1); return p; });
}
