import React, { useEffect, useState } from 'react';

export function Profile({ id, ready }: { id: string; ready: boolean }) {
  if (!ready) {
    return null;
  }
  const [name, setName] = useState(id);
  if (id) {
    useEffect(() => setName(id));
  }
  for (const part of id.split('/')) {
    React.useMemo(() => part, [part]);
  }
  return <span onClick={() => useState(0)}>{name}</span>;
}

function helper() {
  return useState(1);
}

class Legacy extends React.Component {
  render() {
    const [value] = useState(0);
    return value;
  }
}

async function useLoader() {
  await fetch('/');
  return useState(null);
}

export const Wrapped = React.forwardRef(function (props, ref) {
  if (props) {
    return null;
  }
  return useState(ref);
});

export const Memoized = React.memo(() => {
  try {
    useState(1);
  } catch {
    useEffect(() => {});
  }
  return null;
});

useEffect(() => {});
export default { helper, Legacy, useLoader };
