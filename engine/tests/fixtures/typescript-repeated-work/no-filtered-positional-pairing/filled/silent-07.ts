export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (file === undefined) { errors.push(name); continue; } sources.push(file); }
  log(sources.length, errors.length); if (errors.length) throw new Error(errors.join());
  return sources.map((source, at) => `${names[at]}${source}`);
}
