const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (fn) => Promise.race([Promise.resolve(1), rejectAfter(10)]);