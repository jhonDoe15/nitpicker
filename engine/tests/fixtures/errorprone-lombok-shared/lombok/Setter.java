package lombok;

public @interface Setter {
  AccessLevel value() default AccessLevel.PUBLIC;
}
