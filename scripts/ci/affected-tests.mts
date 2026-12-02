import { main } from './selector/cli.mts';

process.exitCode = await main(process.argv.slice(2), process.stdout, process.env);
