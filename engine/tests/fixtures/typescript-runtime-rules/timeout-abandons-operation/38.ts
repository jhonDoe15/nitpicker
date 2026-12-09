const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (args) => Promise.race([sendPayment(args[0]), rejectAfter(10)]);