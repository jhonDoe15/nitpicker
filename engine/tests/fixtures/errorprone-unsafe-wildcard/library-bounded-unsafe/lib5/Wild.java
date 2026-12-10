package lib5;
public class Wild {
  public static <P extends Base<?>> void take(Gen<? super P> g, P p) {}
  public static <P extends Base<?>> Gen<? super P> give(P p) { return null; }
}
