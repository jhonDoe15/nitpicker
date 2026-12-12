package lib;

public interface Shape {
    @Deprecated
    void draw();
    @Deprecated
    default void fill() {}
    @Deprecated(forRemoval = true)
    default void erase() {}
}
