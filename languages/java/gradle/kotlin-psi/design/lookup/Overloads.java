package nitpicker.kotlinpsi.design.lookup;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;
import nitpicker.kotlinpsi.design.index.Hierarchy;
import nitpicker.kotlinpsi.design.index.TypeNames;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Ty;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtExpression;

public final class Overloads {
  private final TypeNames names;
  private final Hierarchy hierarchy;
  private final Function<KtExpression, Ty> typeOf;

  public Overloads(TypeNames names, Hierarchy hierarchy, Function<KtExpression, Ty> typeOf) {
    this.names = names;
    this.hierarchy = hierarchy;
    this.typeOf = typeOf;
  }

  private record Candidate(Fun function, List<Integer> mapping) {}

  public @Nullable Fun pick(List<Fun> functions, List<Arity.Arg> args) {
    List<Candidate> bindable = bindable(functions, args);
    if (bindable.size() > 1) {
      bindable.removeIf(candidate -> !fits(candidate, args));
    }
    return bindable.size() == 1 ? bindable.get(0).function() : null;
  }

  public static boolean anyBindable(List<Fun> functions, List<Arity.Arg> args) {
    return !bindable(functions, args).isEmpty();
  }

  private static List<Candidate> bindable(List<Fun> functions, List<Arity.Arg> args) {
    List<Candidate> bindable = new ArrayList<>();
    for (Fun function : functions) {
      List<Integer> mapping = Arity.bind(function.params, args);
      if (mapping != null) {
        bindable.add(new Candidate(function, mapping));
      }
    }
    return bindable;
  }

  private boolean fits(Candidate candidate, List<Arity.Arg> args) {
    for (int i = 0; i < args.size(); i++) {
      KtExpression expression = args.get(i).expression();
      if (!fits(candidate, i, typeOf.apply(expression))) {
        return false;
      }
    }
    return true;
  }

  private boolean fits(Candidate candidate, int argument, Ty actual) {
    Fun function = candidate.function();
    int index = candidate.mapping().get(argument);
    Ty declared =
        names.resolve(function.params.get(index).getTypeReference(), function.owner.source);
    if (actual.owner != null) {
      return declared.owner == null
          ? !Arity.primitive(String.valueOf(declared.text))
          : hierarchy.subtype(actual.owner, declared.owner);
    }
    return actual.text == null
        || declared.text == null
        || Arity.literalFits(actual.text, declared.text);
  }
}
