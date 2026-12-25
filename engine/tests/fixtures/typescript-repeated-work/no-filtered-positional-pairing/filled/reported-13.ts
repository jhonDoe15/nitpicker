export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  names.forEach((name) => { const file = parse(name); if (file) { sources.push(file); } else { return; } });
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
