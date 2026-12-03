import { useEffect, useLayoutEffect, useState, useReducer, useRef } from 'react';
export function Panel(props) {
  const [value, setValue] = useState(0);
  const [state, dispatch] = useReducer(reducer, 0);
  const previous = useRef(filter);
  useEffect(() => { const { setFilterValues } = props; setFilterValues(filter); });
  return <div />;
}