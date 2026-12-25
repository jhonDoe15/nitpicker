export function overlaps(bookings: Booking[], breaks: Break[]) {
  for (const booking of bookings) {
    for (const pause of breaks) {
      if (pause.start < booking.end) clash(booking, pause);
    }
  }
}