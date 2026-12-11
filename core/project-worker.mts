import { workerStreamsOf, workOnJobs } from './project-job.mts';

await workOnJobs(workerStreamsOf(process), {});
