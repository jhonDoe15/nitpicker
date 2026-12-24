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
      const [words] = await Promise.all([fetch('/api/find?q=' + q), fetch('/api/kinds')]);
      setFound(words);
    };
  return <Input value={text} onChange={(e) => search(e.target.value)} />;
}
