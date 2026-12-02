import { useMutation } from '@tanstack/react-query';
import { useUpdateUser } from './api';

function useSaveMutation() {
  return useMutation({ mutationFn: save });
}

export function Local({ onClose }) {
  const { mutate } = useSaveMutation();
  mutate(values, { onSuccess: () => onClose() });
  const { mutate: voided } = useUpdateUser(2);
  voided(values, { onSuccess: () => onClose() });
  const { mutateAsync } = useUpdateUser(3);
  const run = async () => {
    void mutateAsync(values, { onSuccess: onClose });
  };
  const bound = async () => {
    const result = await mutateAsync(values, { onSuccess: onClose });
  };
  return <div />;
}
