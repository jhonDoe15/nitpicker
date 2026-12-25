export function slots(times: Date[], seats: Seat[]) {
  return times.map((time) => seats.some((seat) => seat.start.toISOString() === time.toISOString()));
}