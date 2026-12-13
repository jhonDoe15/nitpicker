import { useEffect } from 'react';

export function Decorated(props: { a: number }) {
  const val = props.a;
  class Foo {
    static s = 1;
  }
  type Alias = { a: number };
  useEffect(() => {
    class Q {
      m(@dec(val) p: number) {
        return p;
      }
      @dec(val) x = 1;
    }
    let a: Foo.s;
    let b: Alias.a;
    return [Q, a, b];
  }, []);
}

declare function dec(value: unknown): (...args: unknown[]) => void;
