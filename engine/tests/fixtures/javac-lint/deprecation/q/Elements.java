package q;

class Elements {
    @Tagged("old")
    void h() {}
    @Tagged(value = "old")
    void k() {}
    @Tagged(doc = "old")
    void m() {}
}

@interface Tagged {
    @Deprecated
    String value() default "";
    /** @deprecated */
    String doc() default "";
}
