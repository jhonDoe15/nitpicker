export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  outer: for (const names of all) { const sources = []; for (const name of names) { const file = parse(name); if (!file) { continue outer; } sources.push(file); } use(zip(names, sources)); }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
