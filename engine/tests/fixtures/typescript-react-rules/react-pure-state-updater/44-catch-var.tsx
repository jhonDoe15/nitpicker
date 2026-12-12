import { useState, useReducer } from 'react';
export function App() {
  const [n, setN] = useState<number[]>([]);
  setN((p) => { p.push(1); try {} catch (p) { var p = 1; } return p; });
}
