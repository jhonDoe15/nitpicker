const GENERATED_OUTPUT_FOLDER = /(?:^|\/)build\/generated\//u;

export function isGeneratedOutput(filePath: string): boolean {
  return GENERATED_OUTPUT_FOLDER.test(filePath);
}
