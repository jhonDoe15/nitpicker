import { workOnJobs } from './project-job.mts';

await workOnJobs({ input: process.stdin, stdout: process.stdout, stderr: process.stderr });
