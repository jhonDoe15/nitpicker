import { connect, type Socket } from 'node:net';
import { fieldOf, parseJson, textOf } from '../../../values/readers.mts';

export type Answer = { readonly status: number; readonly stderr: string };

export const NO_ANSWER: Answer = { status: -1, stderr: 'no answer' };

export function answerOf(value: unknown): Answer {
  return { status: Number(fieldOf(value, 'status')), stderr: textOf(fieldOf(value, 'stderr')) };
}

export function exchange(address: string, send: (socket: Socket) => void): Promise<Answer> {
  return new Promise((resolve) => {
    const socket = connect(address);
    let text = '';
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => {
      text += chunk;
    });
    socket.on('close', () => {
      resolve(text === '' ? NO_ANSWER : answerOf(parseJson(text)));
    });
    socket.on('error', () => undefined);
    send(socket);
  });
}
