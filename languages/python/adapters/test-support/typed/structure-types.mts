export type Finding = {
  readonly classification?: string;
  readonly tool: string;
  readonly rule: string;
  readonly symbol: string;
  readonly message: string;
};
