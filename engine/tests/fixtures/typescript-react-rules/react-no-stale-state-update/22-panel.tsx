import { useEffect, useState } from 'react';
export function Panel({ api, item }) {
  const [items, setItems] = useState<string[]>([]);
  const [form, setForm] = useState({ name: '', dirty: false });
  const [page, setPage] = useState(0);
  const run = async () => { try { api.check(); await api.save(); } catch { api.report(); } setPage(page + 1); };
  return <button type="button" onClick={run}>{items.length + page}{form.name}</button>;
}