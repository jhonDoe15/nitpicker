package gen;

public @interface Generated {
  String[] value() default {};

  String note() default "";
}
