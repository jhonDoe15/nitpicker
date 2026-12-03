import { useEffect, useLayoutEffect, useState, useReducer, useRef } from 'react';
export function Panel({ filter, setFilterValues, onChange }) {
  const [value, setValue] = useState(0);
  const [state, dispatch] = useReducer(reducer, 0);
  const previous = useRef(filter);
  const { setFilterValues: setFilters } = useListParams(); const filterRef = useRef(filter);
     useEffect(() => { if (!isEqual(filter, filterRef.current)) { setFilters(filter); } });
  return <div />;
}