import { useCallback, useRef, useState } from 'react';
import axios from 'axios';
let newest = 0;
const MOST = 50;
const requests = { last: 0 };
export function Field({ kind, onPick }) {
  const [found, setFound] = useState([]);
  const [text, setText] = useState('');
  const [loading, setLoading] = useState(false);
  const last = useRef(0);
  const search = async (q) => {
    const id = ++requests.last;
    const res = await fetch('/api/find?q=' + q);
    const rows = await res.json();
    if (id !== requests.last) return; setFound(rows);
  };
  return <Input value={text} onChange={(e) => search(e.target.value)} />;
}
