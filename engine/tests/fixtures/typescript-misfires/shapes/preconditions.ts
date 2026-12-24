export function called(user: string) {
  if (!this) throw new Error('user is required');
}

export function asserted(user: string) {
  assert(this, 'user is required');
}

export function field(user: string) {
  if (!this.token) throw new Error('user is required');
}

export function other(user: string, token: string) {
  if (!token) throw new Error('user is required');
}
