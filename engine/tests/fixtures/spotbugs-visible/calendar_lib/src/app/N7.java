package app;
import java.text.SimpleDateFormat;
import java.util.Date;
import lib.Fmt;
public class N7 {
  public static Fmt F = new Fmt();
  public static SimpleDateFormat G = new SimpleDateFormat("yyyy");
  public String viaFmt() { return F.format(new Date()); }
  public String viaPlain() { return G.format(new Date()); }
}
