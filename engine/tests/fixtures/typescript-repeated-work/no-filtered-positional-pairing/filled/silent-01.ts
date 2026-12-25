export function load(text: string): string[] {
  const names = text.split('\n').filter((line) => line !== '');
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (file === undefined) { errors.push(name); continue; } sources.push(file); }
  if (errors.length > 0) { fail(errors); }
  return sources.map((source, at) => `${names[at]}${source}`);
}
