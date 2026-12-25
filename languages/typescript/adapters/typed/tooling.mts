import { resolveTool } from '../../../../core/tooling/tool-resolution.mts';

type ToolLocation = {
  readonly projectRoot?: string;
  readonly bin?: string;
  readonly packageRoot?: string;
};

export type LinkedPolicyFile = { readonly targetPath: string; remove(): void };

type BinaryLocation = ToolLocation & { readonly bin: string };

export function toolBinaryPath(name: string, location: BinaryLocation): string {
  return resolveTool(name, location).binPath;
}
