import { useMutation } from '@tanstack/react-query';
import { useUpdateUserMutation, useSafeMutation, useUpdateUser } from './api';
import { useRemoteMutation } from 'sdk';

export function Handled({ onClose }) {
  const { mutate } = useUpdateUser(1, options);
  mutate(values, { onSuccess: () => onClose() });
  const { mutate: safe } = useUpdateUser(1, { onError: show });
  safe(values, { onSuccess: () => onClose() });
  const { mutate: withError } = useUpdateUserMutation();
  withError(values, { onSuccess: () => onClose(), onError: (error) => toast.error(error.message) });
  const { mutate: read, error } = useUpdateUserMutation();
  read(values, { onSuccess: () => onClose() });
  const { mutate: renamed, status: state } = useUpdateUserMutation();
  renamed(values, { onSuccess: () => onClose() });
  const whole = useUpdateUserMutation();
  whole.mutate(values, { onSuccess: () => onClose() });
  if (whole.error) show(whole.error);
  const passed = useUpdateUserMutation();
  passed.mutate(values, { onSuccess: () => onClose() });
  const { mutate: spread, ...rest } = useUpdateUserMutation();
  spread(values, { onSuccess: () => onClose() });
  const { mutate: settled } = useUpdateUserMutation();
  settled(values, { onSuccess: () => onClose(), onSettled: refresh });
  const { mutate: opaque } = useUpdateUserMutation();
  opaque(values, options);
  const { mutate: spreadOptions } = useUpdateUserMutation();
  spreadOptions(values, { ...shared, onSuccess: () => onClose() });
  const { mutate: safeHook } = useSafeMutation();
  safeHook(values, { onSuccess: () => onClose() });
  const { mutate: remote } = useRemoteMutation();
  remote(values, { onSuccess: () => onClose() });
  const { mutate: handedOver } = useUpdateUserMutation();
  return <Form onSubmit={handedOver} passed={passed} />;
}

export function Awaited({ onClose }) {
  const { mutateAsync } = useUpdateUserMutation();
  async function tried() {
    try {
      await mutateAsync(values, { onSuccess: onClose });
    } catch (e) {
      show(e);
    }
  }
  const caught = () => mutateAsync(values, { onSuccess: onClose }).catch(show);
  const returned = () => mutateAsync(values, { onSuccess: onClose });
  const { mutate: failing } = useMutation({ mutationFn: save, onSuccess: onClose, onError: show });
  failing(values);
  return <div />;
}

export function Dropping({ onClose }) {
  const { mutateAsync } = useUpdateUser(1);
  const save = async (values) => {
    await mutateAsync(values, { onSuccess: () => onClose() });
  };
  const { mutate: hookSuccess } = useUpdateUser(1, { onSuccess: () => onClose() });
  hookSuccess(values);
  const { mutate: renamed } = useUpdateUserMutation();
  renamed(values, { onSuccess: () => { toast.success('Saved'); onClose(); } });
  const { mutate: direct } = useMutation({ mutationFn: save });
  direct(values, { onSuccess: onClose });
  const { mutate: method, isPending } = useMutation({ mutationFn: save });
  method(values, { onSuccess() { onClose(); } });
  const { mutate: twice } = useMutation({ mutationFn: save, onSuccess: onClose });
  twice(values);
  twice(other);
  const whole = useUpdateUserMutation();
  whole.mutate(values, { onSuccess: () => onClose() });
  const submit = () => whole.mutate(values, { onSuccess: () => onClose() });
  const { mutate: member } = api.users.update.useMutation();
  member(values, { onSuccess: () => onClose() });
  const { mutate: given } = useUpdateUserMutation({ onSuccess: () => onClose() });
  given(values);
  const { mutate: each } = useUpdateUserMutation();
  each(first, { onSuccess: () => onClose() });
  each(second, { onSuccess: () => refresh() });
  const { mutateAsync: mixed } = useUpdateUserMutation();
  async function saveMixed() {
    try {
      await mixed(values);
    } catch (e) {
      show(e);
    }
  }
  async function other() {
    await mixed(values, { onSuccess: onClose });
  }
  return <div />;
}
