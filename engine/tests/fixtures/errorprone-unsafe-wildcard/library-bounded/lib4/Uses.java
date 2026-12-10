package lib4;
public class Uses<V extends Derived<V>, B extends Base<B>> {
  public Gen<? super V> sub;
  public Gen<? super B> same;
  public Gen<? super Leaf> leaf;
  public static <X extends Derived<X>> Gen<? super X> pick(X x) { return null; }
  public <Y extends Base<Y>> Gen<? super Y> pickSame(Y y) { return null; }
}
