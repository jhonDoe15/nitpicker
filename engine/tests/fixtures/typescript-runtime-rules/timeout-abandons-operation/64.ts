const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (config) => Promise.race([charge(config), rejectAfter(10)]);