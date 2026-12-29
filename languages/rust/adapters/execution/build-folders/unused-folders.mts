import { useAgedFolder } from '../../../../../core/tooling/cache-folder/aged-folders.mts';

export function useProjectFolder(folder: string, source: string, now = new Date()): void {
  useAgedFolder(folder, source, {
    now,
    describe: 'the Rust build folders are in use',
  });
}
