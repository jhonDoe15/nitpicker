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
      if (kind === 'word') {
        setFound(await (await fetch('/api/words?q=' + q)).json());
      } else if (kind === 'name') {
        setFound(await (await fetch('/api/names?q=' + q)).json());
      }
    };
  return <Input value={text} onChange={(e) => search(e.target.value)} />;
}
