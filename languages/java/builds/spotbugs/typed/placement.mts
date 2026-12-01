export type Placed = {
  readonly text: string;
  readonly levels: Readonly<Record<number, string>>;
  readonly classNamed?: readonly number[];
  readonly placement?: 'arguments' | 'relative' | 'shown';
  readonly fieldsUnderMethod?: true;
};
