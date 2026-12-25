export type TestRunTime = {
  readonly file: string;
  readonly name: string;
  readonly seconds: number;
};

export type TestTimeLimits = Readonly<Record<string, number>>;
