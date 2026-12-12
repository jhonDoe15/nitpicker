package lib;

public @interface Tag {
    @Deprecated
    String old() default "";
    String now() default "";
}
