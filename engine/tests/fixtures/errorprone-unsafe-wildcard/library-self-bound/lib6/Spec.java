package lib6;
import java.util.function.Consumer;
public abstract class Spec<S extends Spec<S, R>, R extends Number> {
  protected <Q extends Number, P extends Spec<? super P, Q>> P route(P spec, Consumer<P> use) { return spec; }
}
