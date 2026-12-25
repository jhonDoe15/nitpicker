import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { HOST_CONFIG_FILE, HOST_MAIN_CLASS } from '../../../config/host-config.mts';
import { READY, SOCKET } from '../../../config/host-files.mts';

export const LABEL_VARIABLE = 'PROBE_LABEL';
const WIRE = pathToFileURL(path.join(import.meta.dirname, '../../wire/host-wire.mts')).href;
const HOST_SOURCE = `
import { createServer } from 'node:net';
import { appendFileSync, writeFileSync } from 'node:fs';
import { decode, encode } from '${WIRE}';
const [dir, key] = process.argv.slice(-3);
appendFileSync(dir + '/directories', process.cwd() + '\\n');
appendFileSync(dir + '/starts', process.env.${LABEL_VARIABLE} + '\\n');
appendFileSync(dir + '/flags', process.argv.slice(2).join(' ') + '\\n');
createServer((socket) => {
  socket.on('data', (data) => {
    const request = decode(data).frames.map(String);
    const wish = request.at(-1);
    if (wish === 'busy') return socket.write(encode(['busy']));
    socket.write(encode(['started']));
    if (wish === 'die') process.exit(1);
    if (wish !== 'hang') socket.write(encode(['3', JSON.stringify(request), 'err']));
  });
}).listen(dir + '/' + key + '${SOCKET}', () => {
  writeFileSync(dir + '/' + key + '${READY}', String(process.pid));
});
setTimeout(() => process.exit(0), 60000);
`;

export type AnsweringHost = {
  readonly hosts: string;
  readonly java: string;
  readonly starts: () => string;
  readonly flags: () => string;
  readonly directories: () => string;
};

export function configureHosts(hosts: string): void {
  writeFileSync(
    path.join(hosts, HOST_CONFIG_FILE),
    JSON.stringify({ owner: process.pid, classpath: '/none', maxHosts: 4 }),
  );
}

export function answeringHost(root: string): AnsweringHost {
  const hosts = path.join(root, 'hosts');
  mkdirSync(hosts, { mode: 0o700 });
  chmodSync(hosts, 0o700);
  const script = path.join(root, 'host.mjs');
  writeFileSync(script, HOST_SOURCE);
  const java = path.join(root, 'java');
  writeFileSync(
    java,
    `#!/bin/sh
case "$*" in *${HOST_MAIN_CLASS}*) exec "${process.execPath}" "${script}" "$@" ;; esac
echo 'openjdk version "21.0.1"' >&2
echo 'java.vendor = probe'
echo 'java.version = 21.0.1'
`,
  );
  chmodSync(java, 0o755);
  return {
    hosts,
    java,
    starts: () => readFileSync(path.join(hosts, 'starts'), 'utf8'),
    flags: () => readFileSync(path.join(hosts, 'flags'), 'utf8'),
    directories: () => readFileSync(path.join(hosts, 'directories'), 'utf8'),
  };
}
