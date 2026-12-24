import { useMemo } from 'react';
export function useSuggestions(users: User[], pending: Invite[]) {
  const pendingIds = useMemo(() => pending.map((invite) => invite.userId), [pending]);
  return useMemo(() => users.filter((user) => !pendingIds.includes(user.id)), [users, pendingIds]);
}