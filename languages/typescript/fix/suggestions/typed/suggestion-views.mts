type LintFix = {
  readonly range?: readonly number[] | undefined;
  readonly text?: string | undefined;
};

export type LintMessage = {
  readonly ruleId?: string | undefined;
  readonly line?: number | undefined;
  readonly fatal?: true | undefined;
  readonly fix?: LintFix | undefined;
  readonly suggestions?:
    | readonly { readonly fix?: LintFix | undefined; readonly messageId?: string | undefined }[]
    | undefined;
};
