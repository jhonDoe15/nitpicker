const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (options) => Promise.race([sendPayment(options), rejectAfter(10)]);