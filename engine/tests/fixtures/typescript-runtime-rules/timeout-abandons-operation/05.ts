const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (signal) => Promise.race([sendPayment(1, signal), rejectAfter(10)]);