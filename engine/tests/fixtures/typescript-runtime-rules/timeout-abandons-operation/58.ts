const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (abortedCount) => Promise.race([charge(abortedCount), rejectAfter(10)]);