package tu.marks;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE_USE)
public @interface Tag {
  String value() default "";

  int rank() default 0;

  long size() default 0L;

  String[] names() default {};

  Class<?> kind() default Object.class;

  java.lang.annotation.ElementType place() default java.lang.annotation.ElementType.FIELD;
}
