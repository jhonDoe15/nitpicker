// héllo 😀 wörld
import { second } from './shared/extra';
import { container } from 'tsyringe';
export const s = '😀' + second('a') + container.resolve('😀');
