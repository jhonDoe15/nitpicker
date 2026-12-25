export function load(text: string): string[] {
  const names = text.split('\n').filter((line) => line !== '');
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (file !== undefined) { sources.push(file); } else { process.exit(1); } }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
