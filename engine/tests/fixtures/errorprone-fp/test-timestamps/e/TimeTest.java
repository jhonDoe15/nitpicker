package e;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;

class TimeTest {
  static class Event {
    ZonedDateTime at;
    String path;
    Event(ZonedDateTime at, String path) { this.at = at; this.path = path; }
    void setAt(ZonedDateTime at) { this.at = at; }
    boolean sent(ZonedDateTime when) { return when.isAfter(at); }
    static Builder builder() { return new Builder(); }
  }

  static class Builder {
    Builder at(ZonedDateTime at) { return this; }
  }

  static String format(ZonedDateTime when) { return when.toLocalDate().toString(); }

  void payload(Event event) {
    Event created = new Event(ZonedDateTime.now(), "/x");
    assertEquals("/x", created.path);
    ZonedDateTime when = ZonedDateTime.now();
    new Event(when, "/y");
    Event.builder().at(ZonedDateTime.now().plusHours(1));
    event.setAt(ZonedDateTime.now());
  }

  void used(Event event) {
    assertTrue(event.sent(ZonedDateTime.now()));
    assertEquals("x", format(ZonedDateTime.now()));
    ZonedDateTime unused = ZonedDateTime.now();
    ZonedDateTime start = ZonedDateTime.now();
    new Event(start, "/z");
    assertTrue(start.isBefore(event.at));
  }

  void asserted(Event event) {
    assertEquals(LocalDateTime.now(), event.at.toLocalDateTime());
    ZonedDateTime expected = ZonedDateTime.now();
    assertEquals(expected, event.at);
    assertTrue(ZonedDateTime.now().isAfter(event.at));
    new Event(ZonedDateTime.now().withDayOfMonth(1).toLocalDate().atStartOfDay(ZoneOffset.UTC), "/d");
  }

  ZonedDateTime mixed() {
    return LocalDateTime.now().atZone(ZoneOffset.UTC);
  }

  int weekday() {
    return LocalDate.now().getDayOfWeek().getValue();
  }

  static class Shift { Shift(int hour) {} }

  void fluent(ZonedDateTime deadline) {
    assertThat(deadline).isBefore(ZonedDateTime.now());
    assertThat(deadline).isEqualTo(ZonedDateTime.now());
  }

  LocalDateTime combined(LocalDateTime day) { return day.with(LocalTime.now()); }

  void hour() { new Shift(LocalTime.now().getHour()); }

  void readBack() {
    Event stored = new Event(ZonedDateTime.now(), "/r");
    assertEquals(LocalDate.now(ZoneOffset.UTC), stored.at.toLocalDate());
  }

  Event kept;

  void keep() { kept = new Event(ZonedDateTime.now(), "/k"); }

  void check() { assertEquals(LocalDate.now(ZoneOffset.UTC), kept.path.isEmpty() ? null : kept.at.toLocalDate()); }
}
