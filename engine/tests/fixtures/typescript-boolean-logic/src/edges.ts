// Ünïcödé 😀 before the cases, so byte and UTF-16 offsets differ.
declare function run(): void;
declare function stop(): void;
declare function next(): boolean;
declare let flag: boolean | undefined;
declare let count: number;
const label = "😀😀";

export function commented(a: number, b: number) {
  if (a < b) {
    // keep
    return true;
  }
  return false;
}

export function inlineComment(a: number, b: number) {
  return !(a /* left */ === b);
}

export function effects(a: number) {
  return !(next() === next()) || !(a == count);
}

export function chained(a: boolean, b: boolean, c: boolean, d: number) {
  return (!a && !b) || (!c && !(d > 1));
}

export function elseIfChain(a: number) {
  if (!(a > 1)) {
    run();
  } else if (a > 2) {
    stop();
  } else {
    run();
  }
}

export function nestedTernary(a: boolean, b: boolean) {
  return a ? (b ? true : false) : false;
}

export function loops(a: number, b: number) {
  do {
    run();
  } while (!(a === b));
  for (let i = 0; !(i >= a); i++) {
    run();
  }
  label: while (!!(a < b)) {
    break label;
  }
}

export class Holder {
  #secret = 1;
  static {
    if (flag) {
      if (count > 1) {
        run();
      }
    }
  }
  check(other: Holder) {
    return !(this.#secret === other.#secret) ? false : true;
  }
}

export function typedUnion(value: boolean | undefined, other: true | false) {
  if (other) {
    return true;
  }
  return false;
}

export function optional(a?: { b: boolean }) {
  return a?.b ? true : false;
}

export function literals(a: string) {
  return !(a === `x${label}`) && !(a === 'y') && !(a === `z`) && !(/q/.test(a) === true);
}

export function bigints(a: bigint) {
  return !(a === 10n) ? !(a === 0x1fn) : !(a === 1_000n);
}

export function multiline(a: number, b: number, c: number) {
  return !(
    a ===
    b
  ) && !(b ===
    c);
}

export function generics<T>(a: T, b: T) {
  return !(a === b) && !((a as unknown) === b);
}

export function returnsInIf(a: number, b: number) {
  if (a > b) return false;
  else return true;
}

export function arrows(items: number[]) {
  return items.filter((item) => !(item === 0)).map((item) => (item > 1 ? true : false));
}

export function sequence(a: number, b: number) {
  return !((a, b) === b);
}

export function assignment(a: number, b: number) {
  return !((a = b) === b);
}

export function nullish(a: boolean | null, b: boolean) {
  return !(a ?? b) ? b : !b;
}

export function typeofTest(a: unknown) {
  return !(typeof a === 'string') && !(typeof a === 'number');
}

export function inOperator(a: object) {
  return !('k' in a) ? true : false;
}

export function voidValue(a: number) {
  return !!(void a) ? 1 : 2;
}

switch (count) {
  case 1:
    if (!flag) {
      run();
    } else {
      stop();
    }
    break;
  default:
    if (count) {
      if (flag) {
        run();
      }
    }
}

export const object = {
  method(a: number) {
    if (!(a < 1)) {
      return false;
    }
    return true;
  },
};
