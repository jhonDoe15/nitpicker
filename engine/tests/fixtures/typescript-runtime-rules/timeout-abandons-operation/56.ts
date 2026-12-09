const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = () => Promise.race([sendPayment({ timeout: 5 }), rejectAfter(10)]);