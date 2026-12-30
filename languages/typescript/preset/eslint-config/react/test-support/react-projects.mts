import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

export function temporaryProjects(): {
  projectWith: (manifest?: string) => string;
  removeProjects: () => void;
} {
  const roots: string[] = [];
  return {
    projectWith: (manifest?: string) => {
      const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-react-scope-'));
      roots.push(root);
      if (manifest !== undefined) {
        writeFileSync(path.join(root, 'package.json'), manifest);
      }
      return root;
    },
    removeProjects: () => {
      for (const root of roots.splice(0)) {
        rmSync(root, { recursive: true, force: true });
      }
    },
  };
}

export function manifestWith(fields: object): string {
  return JSON.stringify({ name: 'app', ...fields });
}
