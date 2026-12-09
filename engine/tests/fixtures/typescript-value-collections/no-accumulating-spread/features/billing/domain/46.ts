let merged = {};
for (const part of parts) {
  merged = { ...merged, ...part } as Merged;
}