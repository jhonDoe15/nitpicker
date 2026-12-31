type ProblemFields = {
  readonly kind: string;
  readonly snippet?: string | undefined;
  readonly columns?: number | undefined;
  readonly values?: number | undefined;
};

export function queryProblemMessage(problem: ProblemFields): string {
  const { kind, snippet, columns, values } = problem;
  if (kind === 'operand') {
    return (
      `The query text \`...${String(snippet)}...\` has a comparison operator with no operand after it, ` +
      'so the statement fails on the path that uses this fragment. Add a bind placeholder or the value.'
    );
  }
  if (kind === 'count') {
    return (
      `The INSERT lists ${String(columns)} columns but ${String(values)} values. ` +
      'Give each column one value or bind placeholder.'
    );
  }
  return (
    `The query parts join into \`...${String(snippet)}...\`, which runs two words together. ` +
    'Start each appended fragment with a space.'
  );
}
