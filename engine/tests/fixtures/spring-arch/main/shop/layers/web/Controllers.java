package shop.layers.web;

import org.springframework.stereotype.Controller;

/** Controllers another controller holds, each through one kind of type. */
public final class Controllers {
  private Controllers() {}

  @Controller
  public static class Other {}

  @Controller
  public static class Nested {}

  @Controller
  public static class Token {}

  @Controller
  public static class Array {}

  @Controller
  public static class Bounded {}

  @Controller
  public static class Built {}

  @Controller
  public static class Held {}
}
