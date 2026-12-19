import { ghApi, parseArguments, run } from './score-labels.mts';

const options = parseArguments(process.argv.slice(2), process.env);
run(ghApi(options.repository), options, (line) => {
  process.stdout.write(`${line}\n`);
});
