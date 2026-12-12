import pino from 'pino';
const log = pino();
run().catch((err) => { const k = typeof err === "object" ? 1 : 2; return k; });