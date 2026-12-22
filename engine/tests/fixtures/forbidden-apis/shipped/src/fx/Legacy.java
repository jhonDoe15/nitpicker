package fx;
import java.util.*;
import java.text.SimpleDateFormat;
public class Legacy {
  Date when;
  Date[] many;
  List<Date> generic;
  Calendar cal() { return null; }
  void fmt(SimpleDateFormat f) {}
  Object make() { return new Date(); }
  Object zone() { return TimeZone.getDefault(); }
  Object cls() { return Date.class; }
  Object arr() { return new Date[3]; }
  Object arr2() { return new Date[2][2]; }
  Object arrCls() { return Date[].class; }
  Object cast(Object o) { return (Date) o; }
  boolean inst(Object o) { return o instanceof Date; }
  Object lam() { java.util.function.Supplier<Object> s = () -> new Date(); return s.get(); }
  Object ref() { java.util.function.Supplier<Date> s = Date::new; return s; }
  java.time.Instant conv(Date d) { return d.toInstant(); }
  static class MyCal extends GregorianCalendar {}
  static class Fine {}
  Object anon() { return new Object() { Date inner = null; void f() { new Date(); } }; }
}
