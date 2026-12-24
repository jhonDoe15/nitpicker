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
  const typed = async (e) => {
        const value = e.target.value.trim();
        setText(value);
        const res = await fetch(`/api/find?q=${value}`);
        const rows = await res.json();
        setFound(rows);
      };
  return <Input value={text} onChange={typed} />;
}
