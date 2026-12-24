import { parentPort, workerData } from 'node:worker_threads';
import { startDecisionWorker } from './decide-serve.mts';

startDecisionWorker(parentPort, workerData);
