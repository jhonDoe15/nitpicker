package nitpicker.kotlinpsi.design.lookup;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.ValueArgument;
import org.jetbrains.kotlin.psi.ValueArgumentName;

public final class Arity {
  private static final Set<String> WHOLE = Set.of("Int", "Long", "Short", "Byte");
  private static final Set<String> DECIMAL = Set.of("Double", "Float");
  private static final Set<String> PRIMITIVES =
      Set.of("String", "Int", "Long", "Short", "Byte", "Boolean", "Double", "Float", "Char");

  private Arity() {}

  public record Arg(@Nullable String name, boolean lambda, KtExpression expression) {
    private static Arg of(ValueArgument argument) {
      ValueArgumentName name = argument.getArgumentName();
      return new Arg(
          name == null ? null : name.getAsName().asString(),
          argument instanceof KtLambdaArgument,
          argument.getArgumentExpression());
    }
  }

  public static List<Arg> args(List<? extends ValueArgument> arguments) {
    List<Arg> args = new ArrayList<>();
    for (ValueArgument argument : arguments) {
      args.add(Arg.of(argument));
    }
    return args;
  }

  public static @Nullable List<Integer> bind(List<KtParameter> params, List<Arg> args) {
    Slots slots = new Slots(params);
    List<Integer> mapping = new ArrayList<>();
    for (Arg arg : args) {
      int index = slots.take(arg);
      if (index < 0) {
        return null;
      }
      mapping.add(index);
    }
    return slots.complete() ? mapping : null;
  }

  private static final class Slots {
    private final List<KtParameter> params;
    private final boolean[] bound;
    private int position;

    Slots(List<KtParameter> params) {
      this.params = params;
      this.bound = new boolean[params.size()];
    }

    int take(Arg arg) {
      int index = indexOf(arg);
      if (index < 0 || (bound[index] && !params.get(index).isVarArg())) {
        return -1;
      }
      bound[index] = true;
      return index;
    }

    boolean complete() {
      for (int i = 0; i < bound.length; i++) {
        if (!(bound[i] || params.get(i).hasDefaultValue() || params.get(i).isVarArg())) {
          return false;
        }
      }
      return true;
    }

    private int indexOf(Arg arg) {
      if (arg.name() != null) {
        return named(arg.name());
      }
      return arg.lambda() ? bound.length - 1 : positional();
    }

    private int named(String name) {
      for (int i = 0; i < bound.length; i++) {
        if (name.equals(params.get(i).getName())) {
          return i;
        }
      }
      return -1;
    }

    private int positional() {
      while (position < bound.length && bound[position] && !params.get(position).isVarArg()) {
        position++;
      }
      return position < bound.length ? position : -1;
    }
  }

  public static String withoutNull(String type) {
    return type.endsWith("?") ? type.substring(0, type.length() - 1) : type;
  }

  public static boolean primitive(String type) {
    return PRIMITIVES.contains(withoutNull(type));
  }

  public static boolean literalFits(String literal, String parameter) {
    String type = withoutNull(parameter);
    if (!PRIMITIVES.contains(type)) {
      return true;
    }
    return switch (literal) {
      case "Int" -> WHOLE.contains(type);
      case "Double" -> DECIMAL.contains(type);
      default -> literal.equals(type);
    };
  }
}
