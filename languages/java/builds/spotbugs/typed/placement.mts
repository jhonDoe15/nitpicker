export type Placed = {
  readonly text: string;
  readonly levels: Readonly<Record<number, string>>;
  readonly classNamed?: readonly number[];
  readonly placement?: 'arguments' | 'relative' | 'shown';
  readonly fieldsUnderMethod?: true;
  readonly callerFirst?: true;
};

const NAMED_PLACEMENT: Readonly<Record<NonNullable<Placed['placement']>, boolean>> = {
  arguments: false,
  relative: true,
  shown: true,
};

export function placesByName(placed: Placed): boolean {
  return placed.placement !== undefined && NAMED_PLACEMENT[placed.placement];
}

export function placesByArguments(placed: Placed): boolean {
  return placed.placement === 'arguments';
}
