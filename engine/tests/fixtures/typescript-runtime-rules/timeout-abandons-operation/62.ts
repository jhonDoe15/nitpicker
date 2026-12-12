const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (context) => Promise.race([charge(context), rejectAfter(10)]);