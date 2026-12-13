import { useState, useMemo } from 'react';

export function* useGenerated() {
  try {
    yield useState(0);
  } catch (error) {
    readError(error);
    useState(error);
  } finally {
    useMemo(() => 1, []);
  }
  const n = (a && b) ?? useState(2);
  return n;
}

export function Outer() {
  while (ready()) {
    while (!ready()) {
      useState(1);
    }
    while (true) {
      useMemo(() => 0, []);
    }
    const later = useState(2);
    later;
  }
  return null;
}
while (1) {
  readError(useState());
}

declare const a: boolean, b: boolean;
declare function ready(): boolean;
declare function readError(error: unknown): void;
