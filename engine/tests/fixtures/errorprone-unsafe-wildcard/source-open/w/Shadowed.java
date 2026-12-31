package w;

public class Shadowed<U> {
    void local() {
        class Plain<T extends Number> {}
        Plain<? super U> shadowed = null;
    }
}
