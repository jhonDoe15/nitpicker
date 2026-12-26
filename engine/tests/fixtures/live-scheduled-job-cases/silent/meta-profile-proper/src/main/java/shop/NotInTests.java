package shop;
import java.lang.annotation.*;
@Retention(RetentionPolicy.RUNTIME) @org.springframework.context.annotation.Profile("!test")
public @interface NotInTests {}
