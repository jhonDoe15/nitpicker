package demo;

import java.util.List;
import static java.lang.Math.max;

public class Switches {
  enum Kind { A, B, C }

  sealed interface Shape permits Circle, Square {}

  record Circle(double radius) implements Shape {}

  record Square(double side) implements Shape {}

  static int oldStyle(int code) {
    switch (code) {
      case 1:
      case 2:
        return 10;
      case 3:
        return 30;
      default:
        return 0;
    }
  }

  static String arrow(Kind kind) {
    return switch (kind) {
      case A -> "a";
      case B -> "b";
      default -> "c";
    };
  }

  static void arrowStatement(Kind kind) {
    switch (kind) {
      case A -> System.out.println("a");
      case B, C -> System.out.println("bc");
    }
  }

  static void arrowBlock(Kind kind) {
    switch (kind) {
      case A -> {
        System.out.println(1);
      }
      default -> { }
    }
  }

  static double area(Shape shape) {
    return switch (shape) {
      case Circle c when c.radius() > 10 -> 0;
      case Circle c -> Math.PI * c.radius() * c.radius();
      case Square(double side) -> side * side;
    };
  }

  static String describe(Object value) {
    if (value instanceof String text && !text.isEmpty() || value == null) {
      return "text";
    }
    return value instanceof Integer ? "int" : "other";
  }

  static String yielding(int n) {
    return switch (n) {
      case 1:
        yield "one";
      default: {
        yield "many";
      }
    };
  }

  static String nullDefault(Object value) {
    return switch (value) {
      case null, default -> "x";
    };
  }

  static int pick(List<Integer> values, boolean flag) {
    return flag && !values.isEmpty() ? max(values.get(0), 1) : 0;
  }
}
