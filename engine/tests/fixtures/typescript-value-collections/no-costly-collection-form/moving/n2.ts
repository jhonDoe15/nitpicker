export const f = (xs: X[], d?: D) => xs.map((x) => d?.rows?.find((r) => r.id === x.id));
