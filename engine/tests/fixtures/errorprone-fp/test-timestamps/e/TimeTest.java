package e;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;

import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;

class TimeTest {
  static class Voucher {
    final LocalDateTime due;
    Voucher(LocalDateTime due) { this.due = due; }
    boolean late() { return LocalDateTime.now(ZoneOffset.UTC).isAfter(due); }
    long dueSecond() { return due.toEpochSecond(ZoneOffset.UTC); }
    String dueDay() { return due.toLocalDate().toString(); }
  }

  static class VoucherCheck {
    VoucherCheck dueBefore(LocalDateTime limit) { return this; }
  }

  static class Parcel {
    final ZonedDateTime sent;
    final String label;
    Parcel(ZonedDateTime sent, String label) { this.sent = sent; this.label = label; }
  }

  void payload() {
    Parcel parcel = new Parcel(ZonedDateTime.now(), "/q");
    assertEquals("/q", parcel.label);
  }

  void expiry() {
    Voucher voucher = new Voucher(LocalDateTime.now().plusMinutes(5));
    assertFalse(voucher.late());
  }

  void epoch() {
    Voucher voucher = new Voucher(LocalDateTime.now());
    assertEquals(Instant.now().getEpochSecond(), voucher.dueSecond());
  }

  void day() {
    Voucher voucher = new Voucher(LocalDateTime.now());
    assertEquals(LocalDate.now(ZoneOffset.UTC).toString(), voucher.dueDay());
  }

  void fluent() {
    new VoucherCheck().dueBefore(LocalDateTime.now());
  }

  void library(ZonedDateTime deadline) {
    assertThat(deadline).isBefore(ZonedDateTime.now());
  }

  void pinned() {
    new Parcel(ZonedDateTime.now(ZoneOffset.UTC), "/z");
  }
}
