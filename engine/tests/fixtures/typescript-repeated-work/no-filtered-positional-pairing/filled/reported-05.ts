export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const [at, name] of names.entries()) { const file = parse(name); if (file === undefined) { continue; } sources.push(file); }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
