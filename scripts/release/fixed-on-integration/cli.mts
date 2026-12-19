import { main } from './fixed-on-integration.mts';

main(process.argv.slice(2), process.env, { out: process.stdout, err: process.stderr });
