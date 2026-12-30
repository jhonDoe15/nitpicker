export function testAreaGlobsFor(layout: {
  readonly testGlobs: readonly string[];
  readonly sourceTestDirectoryGlobs: readonly string[];
}): string[] {
  return [...layout.testGlobs, ...layout.sourceTestDirectoryGlobs];
}
