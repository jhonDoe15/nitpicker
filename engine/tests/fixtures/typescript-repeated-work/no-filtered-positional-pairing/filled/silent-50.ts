export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  const all = names.map((name) => { sources.push(parse(name)); return name; });
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
