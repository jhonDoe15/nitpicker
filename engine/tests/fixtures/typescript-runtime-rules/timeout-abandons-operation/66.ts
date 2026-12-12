const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
const P = Promise; export const run = () => P.race([sendPayment(), rejectAfter(10)]);