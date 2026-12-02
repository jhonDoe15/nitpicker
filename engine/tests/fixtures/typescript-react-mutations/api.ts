import { useMutation } from '@tanstack/react-query';

export function useUpdateUserMutation() {
  return useMutation({ mutationFn: update });
}
export const useUpdateUser = (id: string) => useMutation({ mutationFn: (v) => update(id, v) });
export function useSafeMutation() {
  return useMutation({ mutationFn: update, onError: report });
}
