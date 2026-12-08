declare const rows: Row[], out: unknown[], src: { a: string[] };
type K = string;
for (const row of rows) { out.push([...(src as unknown as (a: K) => void as unknown as typeof src).a]); }
for (const row of rows) { out.push([...(src as { [P in "a"]: string[] }).a]); }
for (const row of rows) { out.push([...src.a]); }
