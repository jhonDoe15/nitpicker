export function useIsClient() {
  return typeof window !== 'undefined';
}

export const useHasDocument = () => typeof document !== 'undefined' && !(typeof navigator === 'undefined');

export function useCounter() {
  return 1;
}
