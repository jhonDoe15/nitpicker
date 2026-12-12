import { useReducer, useState } from 'react';
function external(state, action) { return { ...state, count: state.count + action.by }; }
export function Panel({ item, onChange, format }) {
  const [items, setItems] = useState<string[]>([]);
  const [tags, setTags] = useState(new Set<string>());
  const [byId, setById] = useState(() => new Map());
  const [form, setForm] = useState({ name: '', open: false });
  const [when, setWhen] = useState(start);
  const [count, setCount] = useState(0);
  function local(list: string[], action) { list.push(action); return list; } const [state, dispatch] = useReducer(local, []); const run = () => { dispatch(item); };
  return <button type="button" onClick={run}>{items.length + count + tags.size + byId.size}{form.name}{String(when)}</button>;
}