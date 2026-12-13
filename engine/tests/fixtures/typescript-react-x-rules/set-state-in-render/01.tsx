import React, { useState } from 'react';

export function A() {
  const [n, setN] = useState(0);
  setN(1);
  if (n) setN(2);
  const f = () => setN(3);
  n && setN(4);
  return <div onClick={f} />;
}

export function B() {
  const [a, setA] = useState(0);
  if (a) return null;
  setA(1);
  return <div />;
}

export function useC() {
  const [c, setC] = useState(0);
  setC(c + 1);
  return c;
}

export function D() {
  const s = useState(0);
  s[1](2);
  s.at(1)(3);
  const [, setX] = useState(0);
  setX(2);
  const [first] = useState(0);
  first;
  return null;
}

export const E = () => {
  const [v, setV] = React.useState(0);
  setV(1);
  return null;
};

export function F() {
  const [p, setP] = useState(0);
  function Inner() {
    setP(1);
    return null;
  }
  setP(2);
  return <Inner />;
}

export function helper() {
  const [h, setH] = useState(0);
  setH(1);
  return h;
}

export const G = function G() {
  const [g, setG] = useState(0);
  switch (g) {
    case 1:
      setG(2);
  }
  setG((setG as never) ?? 1);
  return null;
};
