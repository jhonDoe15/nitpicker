const micromatch = require("micromatch");
export function each(groups: string[][], pattern: string) { for (const group of groups) { micromatch(group, pattern); } }