import { reactMajorFrom } from '../eslint-config/react/rules/third-party-rules.mts';

const UPGRADE_NOTE = / Applies when you upgrade \S+ to \d+ or later\.$/u;

export function upgradeNote(name: string, major: number): string {
  return ` Applies when you upgrade ${name} to ${String(major)} or later.`;
}

export function carriesUpgradeNote(ruleId: string, message: string): boolean {
  return ruleId in reactMajorFrom && UPGRADE_NOTE.test(message);
}
