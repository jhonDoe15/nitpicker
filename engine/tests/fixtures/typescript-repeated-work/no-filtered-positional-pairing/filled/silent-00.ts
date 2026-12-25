export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  const add = (name) => { sources.push(name); }; names.map(add);
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
