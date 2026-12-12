import { useReducer, useState } from 'react';
function external(state, action) { return { ...state, count: state.count + action.by }; }
export function Panel({ item, onChange, format }) {
  const [items, setItems] = useState<string[]>([]);
  const [tags, setTags] = useState(new Set<string>());
  const [byId, setById] = useState(() => new Map());
  const [form, setForm] = useState({ name: '', open: false });
  const [when, setWhen] = useState(start);
  const [count, setCount] = useState(0);
  const local = (current, action) => { setCount(action.by); return current; }; const [state, dispatch] = useReducer(local, 0); const [other, send] = useReducer(local, 0); const run = () => { dispatch(item); send(item); };
  return <button type="button" onClick={run}>{items.length + count + tags.size + byId.size}{form.name}{String(when)}</button>;
}