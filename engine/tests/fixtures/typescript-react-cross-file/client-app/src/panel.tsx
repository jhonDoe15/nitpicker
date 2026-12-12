'use client';
import { use } from 'react';

async function loadItems() { return []; }

export function Panel() {
  const items = use(loadItems());
  return <p>{items.length}</p>;
}
