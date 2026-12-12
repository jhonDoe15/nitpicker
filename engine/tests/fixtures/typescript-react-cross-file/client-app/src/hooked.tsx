import { use, useState } from 'react';

async function loadItems() { return []; }

export function Hooked() {
  const [count] = useState(0);
  const items = use(loadItems());
  return <p>{count}{items.length}</p>;
}
