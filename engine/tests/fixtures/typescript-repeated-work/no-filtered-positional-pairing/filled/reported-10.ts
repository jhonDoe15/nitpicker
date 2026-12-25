export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (file !== undefined) { sources.push(file); } else { log(name); } }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
