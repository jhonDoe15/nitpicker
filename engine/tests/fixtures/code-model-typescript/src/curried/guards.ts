import { verify } from '../store/repo';

export const guard = (role: string) => async (token: string) => {
  const user = await verify(token);
  if (user.role !== role) {
    throw new RangeError(role);
  }
  return user;
};
