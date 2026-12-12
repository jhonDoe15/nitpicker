import { useEffect, useState } from 'react';
export function Panel({ api, item }) {
  const [items, setItems] = useState<string[]>([]);
  const [form, setForm] = useState({ name: '', dirty: false });
  const [page, setPage] = useState(0);
  const run = () => { setForm((current) => ({ ...current, name: item })); setForm((current) => ({ ...current, dirty: true })); };
  return <button type="button" onClick={run}>{items.length + page}{form.name}</button>;
}