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
  const findWords = async (q) => {
        const id = ++newest;
        const res = await fetch('/api/find?q=' + q);
        return id === newest ? res.json() : null;
      };
      const search = async (q) => { const rows = await findWords(q); if (rows) setFound(rows); };
  return <Input value={text} onChange={(e) => search(e.target.value)} />;
}
