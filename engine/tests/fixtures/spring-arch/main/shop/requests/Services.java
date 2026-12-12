package shop.requests;

import java.util.ArrayList;
import java.util.List;

public final class Services {
  public static AuditTrail audit = new AuditTrail();
  public static final List<String> RECENT = new ArrayList<>();

  private Services() {}
}
