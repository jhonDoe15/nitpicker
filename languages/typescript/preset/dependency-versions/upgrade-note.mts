export const reactMajorFrom: Readonly<Record<string, number>> = {
  'react-x/refs': 18,
  'react-x/no-forward-ref': 19,
  'react-x/no-context-provider': 19,
};

const UPGRADE_NOTE = / Applies when you upgrade \S+ to \d+ or later\.$/u;

export function upgradeNote(name: string, major: number): string {
  return ` Applies when you upgrade ${name} to ${String(major)} or later.`;
}

export function carriesUpgradeNote(ruleId: string, message: string): boolean {
  return Object.hasOwn(reactMajorFrom, ruleId) && UPGRADE_NOTE.test(message);
}
