export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  names.forEach((name) => { if (!name) { return; } sources.push(parse(name)); });
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
