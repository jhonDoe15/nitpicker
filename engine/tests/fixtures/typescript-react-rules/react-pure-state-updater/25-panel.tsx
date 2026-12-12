import { useReducer, useState } from 'react';
function external(state, action) { return { ...state, count: state.count + action.by }; }
export function Panel({ item, onChange, format }) {
  const [items, setItems] = useState<string[]>([]);
  const [tags, setTags] = useState(new Set<string>());
  const [byId, setById] = useState(() => new Map());
  const [form, setForm] = useState({ name: '', open: false });
  const [when, setWhen] = useState(start);
  const [count, setCount] = useState(0);
  const [state, dispatch] = useReducer(external, { count: 0 }); const run = () => { setCount((current) => { dispatch({ by: current }); return current + 1; }); };
  return <button type="button" onClick={run}>{items.length + count + tags.size + byId.size}{form.name}{String(when)}</button>;
}