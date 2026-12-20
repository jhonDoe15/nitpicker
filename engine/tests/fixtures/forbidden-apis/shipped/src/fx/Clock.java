package fx;
import java.time.*;
public class Clock {
  Object a() { return LocalDate.now(); }
  Object b() { return Instant.now(); }
  Object c() { return LocalDate.now(ZoneId.of("UTC")); }
  Object d() { return Year.now(); }
  Object e() { java.util.function.Supplier<Instant> s = Instant::now; return s; }
  Object f() { return LocalDateTime.now(java.time.Clock.systemUTC()); }
  Object g() { return java.util.stream.Stream.of(1).map(i -> LocalTime.now()).count(); }
  Object h() { return ZonedDateTime.now() + "" + OffsetDateTime.now() + OffsetTime.now() + YearMonth.now() + MonthDay.now(); }
  static final Object STATIC = LocalDate.now();
  static { Instant.now(); }
}
