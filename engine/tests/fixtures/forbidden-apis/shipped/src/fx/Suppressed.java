package fx;
import de.thetaphi.forbiddenapis.SuppressForbidden;
import java.util.Date;
public class Suppressed {
  @SuppressForbidden Date field;
  Date unsuppressed;
  @SuppressForbidden void m() { new Date(); Runnable r = () -> new Date(); r.run(); }
  void n() { new Date(); }
  @SuppressForbidden Suppressed() { new Date(); }
  @Deprecated void dep(Date d) { new Date(); }
  @Deprecated Date depField;
  @SuppressForbidden static class Inner { Date x; void y() { new Date(); } }
}
@SuppressForbidden class WholeClass { Date x; void y() { new Date(); Thread.currentThread().start(); } }
