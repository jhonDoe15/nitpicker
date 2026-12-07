import { useEffect, useLayoutEffect, useState, useReducer, useRef } from 'react';
export function Panel({ filter, setFilterValues, onChange }) {
  const [value, setValue] = useState(0);
  const [state, dispatch] = useReducer(reducer, 0);
  const previous = useRef(filter);
  useEffect(() => { const id = setTimeout(() => setValue(1), 10); return () => clearTimeout(id); });
  return <div />;
}