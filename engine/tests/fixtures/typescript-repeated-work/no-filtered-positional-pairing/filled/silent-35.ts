export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (file === undefined) { errors.push(name); continue; } sources.push(file); }
  if (errors.length < 1) { use(text); } else { return []; }
  return sources.map((source, at) => `${names[at]}${source}`);
}
