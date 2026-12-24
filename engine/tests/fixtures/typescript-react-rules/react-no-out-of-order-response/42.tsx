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
  const read = async (e) => {
        const res = await fetch('/api/sign?name=' + e.target.files[0].name);
        setFound(await res.json());
      };
  return <Input value={text} onChange={read} />;
}
