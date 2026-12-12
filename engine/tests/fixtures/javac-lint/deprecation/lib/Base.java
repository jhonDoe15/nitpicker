package lib;

public class Base implements Shape {
    public void draw() {}
    @Deprecated
    public void spin() {}
    @Deprecated
    protected void turn() {}
    @Deprecated
    public static void helper() {}
    /** Old.
     * @deprecated use spin */
    public void roll() {}
    @SuppressWarnings("x")
    /** @deprecated after the annotation */
    public void late() {}
    /**
     * @deprecatedNot really
     */
    public void notDeprecated() {}
    /** text @deprecated inline */
    public void inline() {}
}
