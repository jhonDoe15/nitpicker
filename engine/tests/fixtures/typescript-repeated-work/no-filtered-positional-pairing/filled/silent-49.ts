export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); try { sources.push(file); } catch { use(name); } }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
