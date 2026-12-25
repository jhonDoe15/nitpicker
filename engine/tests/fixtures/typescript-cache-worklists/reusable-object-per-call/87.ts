export const days = () =>
  [1, 2, 3].map((day) => new Date(2024, 0, day).toLocaleDateString('en-US', { weekday: 'short' }));
