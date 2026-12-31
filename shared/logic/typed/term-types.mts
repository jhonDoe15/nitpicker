type Range = readonly [number, number];

export type ModelName = 'size' | 'index' | 'absolute' | 'random' | 'stable';

export type Term = {
  readonly kind: string;
  readonly value: string | undefined;
  readonly children: Term[];
  readonly range: Range | undefined;
  readonly loose?: true;
  readonly assignment?: true;
  readonly boolean?: true;
  readonly integer?: true;
  readonly signed?: true;
  readonly bits?: number;
  readonly model?: ModelName;
};
