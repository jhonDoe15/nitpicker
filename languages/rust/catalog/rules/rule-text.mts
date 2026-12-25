export type RuleText = {
  readonly rule: string;
  readonly summary: string;
  readonly why: string;
  readonly allowed: string;
  readonly heldBack?: string;
  readonly reportOnly?: true;
};
