export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (errors.length > 0) throw new Error(errors.join()); if (file === undefined) { errors.push(name); continue; } sources.push(file); }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
