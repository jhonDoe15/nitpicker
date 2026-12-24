import { loadMochaClass, runEachFileOnce } from './mocha-class.mts';

async function keepFilesUnique(script: string) {
  try {
    runEachFileOnce(await loadMochaClass(script));
    return { unique: true };
  } catch (error) {
    return { unavailable: error };
  }
}

export async function mochaHooks(argv: readonly string[] = process.argv): Promise<object> {
  await keepFilesUnique(argv[1] ?? '');
  return {};
}
