import { TITLES } from '../titles/titles';

export const SPREAD_TITLES: Readonly<Record<string, string>> = {
  ...TITLES,
  java: 'JAVA',
  python: 'PYTHON',
  kotlin: 'KOTLIN',
  go: 'GO',
};
