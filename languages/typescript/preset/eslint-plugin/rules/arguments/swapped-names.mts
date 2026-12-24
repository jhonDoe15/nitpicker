const SUFFIX = /(?:_[a-z]|\d+)$/u;
const SINGLE_LETTER = /^[a-z]$/u;
const CONSTANT_NAME = /^[A-Z][A-Z0-9_]+$/u;
const PAIRS: readonly (readonly [string, string])[] = [
  ['left', 'right'],
  ['lhs', 'rhs'],
];

function plainName(name: string): string {
  return name.replace(/^_+/u, '').toLowerCase();
}

function stemOf(name: string): string {
  return plainName(name).replace(SUFFIX, '');
}

function interchangeable(first: string, second: string): boolean {
  const one = plainName(first);
  const two = plainName(second);
  if (SINGLE_LETTER.test(one) && SINGLE_LETTER.test(two)) {
    return true;
  }
  if (
    PAIRS.some(
      ([left, right]) => (one === left && two === right) || (one === right && two === left),
    )
  ) {
    return true;
  }
  const stem = stemOf(first);
  return stem !== '' && stem === stemOf(second);
}

export type Swap = {
  readonly index: number;
  readonly other: number;
  readonly data: {
    readonly passed: string;
    readonly slot: string;
    readonly other: string;
    readonly otherSlot: string;
  };
};

export type Parameter = { readonly name: string; readonly type: string };

type SwapCall = {
  readonly parameters: readonly Parameter[];
  readonly names: readonly string[];
  readonly given: readonly (string | undefined)[];
  readonly count: number;
  readonly recursive: boolean;
};

type Candidate = {
  readonly index: number;
  readonly other: number;
  readonly name: string;
  readonly slot: string;
  readonly first: Parameter;
  readonly second: Parameter;
};

function candidateAt(call: SwapCall, index: number, first: Parameter): Candidate | undefined {
  const { parameters, names, given, count } = call;
  const name = given[index];
  if (name === undefined) {
    return undefined;
  }
  const other = names.indexOf(plainName(name));
  const slot = given[other];
  const second = parameters[other];
  if (other === index || other >= count || slot === undefined || second === undefined) {
    return undefined;
  }
  return { index, other, name, slot, first, second };
}

function isMoved({ names, recursive }: SwapCall, candidate: Candidate): boolean {
  const { index, other, name, slot, first, second } = candidate;
  return (
    other < index &&
    !names.includes(plainName(slot)) &&
    !recursive &&
    !CONSTANT_NAME.test(name) &&
    first.type !== second.type
  );
}

function isSwapped(call: SwapCall, candidate: Candidate): boolean {
  const { index, other, slot, first, second } = candidate;
  const exchange = plainName(slot) === call.names[index];
  return (
    plainName(slot) !== call.names[other] &&
    (exchange || isMoved(call, candidate)) &&
    !interchangeable(first.name, second.name)
  );
}

function swapAt(call: SwapCall, index: number, first: Parameter): Swap | undefined {
  const candidate = candidateAt(call, index, first);
  if (candidate === undefined || !isSwapped(call, candidate)) {
    return undefined;
  }
  const { other, name, slot, second } = candidate;
  const data = { passed: name, slot: first.name, other: slot, otherSlot: second.name };
  return { index, other, data };
}

export function findSwaps(
  parameters: readonly Parameter[],
  given: readonly (string | undefined)[],
  recursive: boolean,
): Swap[] {
  const count = Math.min(parameters.length, given.length);
  const names = parameters.map(({ name }) => plainName(name));
  if (new Set(names.slice(0, count)).size !== count) {
    return [];
  }
  const call = { parameters, names, given, count, recursive };
  const swaps: Swap[] = [];
  for (const [index, parameter] of parameters.slice(0, count).entries()) {
    const swap = swapAt(call, index, parameter);
    if (
      swap !== undefined &&
      !swaps.some((found) => found.index === swap.other && found.other === swap.index)
    ) {
      swaps.push(swap);
    }
  }
  return swaps;
}
