export function take(users: User[], seats: Seat[]) {
  for (const user of users) {
    for (const seat of seats) {
      if (seat.userId === user.id) seats.splice(seats.indexOf(seat), 1);
    }
  }
}