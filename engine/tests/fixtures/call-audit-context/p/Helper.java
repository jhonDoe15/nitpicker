package p;

/** Compiled with the fixture but not given to the engine, so calls to it stay unresolved. */
public class Helper {
    public static Helper make() {
        return new Helper();
    }
}
