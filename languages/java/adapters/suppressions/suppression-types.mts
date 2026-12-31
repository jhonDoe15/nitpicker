export type SuppressionTool = 'pmd' | 'spotbugs' | 'errorprone';

export type InlineFinding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly identity: string;
  readonly message: string;
  readonly classification: string;
  readonly location: { readonly line: number };
};
