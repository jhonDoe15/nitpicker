const partialPattern = /(?:ac?|\wb?)a/;
export const bar = RegExp("^(?:" + partialPattern.source + ")+$");
