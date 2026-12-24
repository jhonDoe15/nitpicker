function foldersOf(file: string): string[] {
  const parts = file.split('/').slice(0, -1);
  return parts.map((_, index) => parts.slice(0, index + 1).join('/'));
}

export function inMatchingFolder(matches: (folder: string) => boolean): (file: string) => boolean {
  const verdicts = new Map<string, boolean>();
  function isMatching(folder: string): boolean {
    const known = verdicts.get(folder);
    if (known !== undefined) {
      return known;
    }
    const verdict = matches(folder);
    verdicts.set(folder, verdict);
    return verdict;
  }
  return (file) => foldersOf(file).some(isMatching);
}
