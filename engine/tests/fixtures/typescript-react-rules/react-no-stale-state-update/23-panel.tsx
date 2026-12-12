import { useEffect, useState } from 'react';
export function Panel({ api, item }) {
  const [items, setItems] = useState<string[]>([]);
  const [form, setForm] = useState({ name: '', dirty: false });
  const [page, setPage] = useState(0);
  useEffect(() => { let cancelled = false; const run = async () => { await api.save(); if (cancelled) { return; } setForm({ ...form, dirty: false }); }; void run(); return () => { cancelled = true; }; }, [form]); const run = () => {};
  return <button type="button" onClick={run}>{items.length + page}{form.name}</button>;
}