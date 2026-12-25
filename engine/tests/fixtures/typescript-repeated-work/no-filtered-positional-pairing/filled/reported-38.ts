export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  let count = 0; for (const name of names) { const file = parse(name); if (!file) { count += 1; continue; } sources.push(file); }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
