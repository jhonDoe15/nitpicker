export function load(text: string): string[] {
  const names = text.split('\n').filter((line) => line !== '');
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); for (const part of file) { if (!part) continue; use(part); } sources.push(file); }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
