package base.a;
public interface Face {
    void faced(Thing t);
    default void defaulted(Thing t) {
    }
}
