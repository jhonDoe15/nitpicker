package shop.state.evidence;

public final class Locator {
  public static StatusRegistry registry = new StatusRegistry();
  public static StatusRegistry byUser = new StatusRegistry();
  public static StatusRegistry copied = new StatusRegistry();
  public static String lastDetails;

  private Locator() {}

  public static StatusRegistry registry() {
    return registry;
  }
}
