export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  outer: for (const name of names) { const file = parse(name); for (const part of file) { if (!part) continue outer; } sources.push(file); }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
