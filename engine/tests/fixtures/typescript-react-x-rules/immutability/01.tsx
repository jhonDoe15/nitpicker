import { useEffect, useReducer, useRef, useState } from 'react';
import { useNavigate } from 'react-router';

let counter = 0;

export function List({ items, onPick }: { items: string[]; onPick: { name: string; a: { b: number } } }) {
  items.sort();
  items.push('x');
  const copy = [...items];
  copy.push('y');
  const shallow = { ...onPick };
  shallow.a.b = 1;
  shallow.name = 'top';
  for (const item of items) {
    item.done = true;
  }
  delete onPick.name;
  [onPick.name, counter] = ['a', 1];
  return <ul>{items.map((item) => <li key={item}>{item}</li>)}</ul>;
}

export function Counter() {
  const [state, setState] = useState({ count: 0 });
  const [rows] = useReducer((current: number[]) => current, []);
  state.count++;
  rows.reverse();
  const navigate = useNavigate();
  navigate.push('/');
  const ref = useRef({ a: 1 });
  ref.current.a = 2;
  const formRef = { current: { value: 1 } };
  formRef.current.value = 3;
  let local = 0;
  const bump = () => {
    local += 1;
    counter += 1;
  };
  const handler = () => {
    state.count = 3;
  };
  function named() {
    local = 5;
  }
  useEffect(bump, []);
  setState(state);
  return (
    <button onClick={bump} onBlur={handler} onFocus={named} onKeyDown={() => named()}>
      {local}
    </button>
  );
}

function useTotal(values: number[]) {
  let total = 0;
  const add = (value: number) => {
    total += value;
  };
  values.forEach(add);
  return add;
}

export const Arrow = ({ list }: { list: number[] }) => {
  const sorted = list;
  sorted.sort();
  return <p>{sorted.length}</p>;
};

class Legacy {
  method(props: { a: number }) {
    props.a = 1;
  }
}

export { useTotal, Legacy };
