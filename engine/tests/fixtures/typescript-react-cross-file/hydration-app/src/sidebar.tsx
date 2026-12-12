import { useState } from 'react';
import { useClient, useCounter } from './hooks';
import { useHasDocument } from './use-is-client';

const isBrowser = typeof window !== 'undefined';

export function Sidebar({ items }: { items: string[] }) {
  const client = useClient();
  const counter = useCounter();
  const hasDocument = useHasDocument();
  return (
    <div>
      {isBrowser ? <Wide /> : <Narrow />}
      {client && <Wide />}
      {counter ? <Wide /> : <Narrow />}
      {hasDocument ? <Wide /> : null}
      {typeof window === 'undefined' && <Narrow />}
      <ul>{items.map((item) => ('document' in globalThis ? <li key={item}>{item}</li> : <li key={item} />))}</ul>
    </div>
  );
}

function Wide() {
  return <section />;
}

function Narrow() {
  return <aside />;
}
