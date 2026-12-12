const parseRule = (text: string) => JSON.parse(text) as unknown;
export function f(rows: Row[]) { const out = []; for (const row of rows) { out.push(parseRule(row.rule)); } return out; }