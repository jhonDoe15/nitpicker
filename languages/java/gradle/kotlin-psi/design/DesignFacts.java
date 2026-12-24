package nitpicker.kotlinpsi.design;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.io.PrintStream;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.index.Index;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.resolve.Ctx;

public final class DesignFacts {
  private final PrintStream problems;
  private final Ctx ctx;
  private final Set<String> failed = new HashSet<>();

  private DesignFacts(PrintStream problems, Ctx ctx) {
    this.problems = problems;
    this.ctx = ctx;
  }

  public static Map<String, Object> build(
      PrintStream problems, List<Source> sources, boolean published) {
    Index index = new Index(sources);
    Ctx ctx = new Ctx(index, published && Published.library(index));
    return new DesignFacts(problems, ctx).facts(sources);
  }

  private Map<String, Object> facts(List<Source> sources) {
    List<Object> modules = new ArrayList<>();
    for (Source source : sources) {
      modules.add(m("file", source.path, "role", "production"));
    }
    List<Map<String, Object>> callables = callables();
    Missing missing = new Missing(failed);
    List<Object> types = missing.without(TypeFacts.build(ctx));
    return m("modules", modules, "types", types, "callables", missing.without(callables));
  }

  private List<Map<String, Object>> callables() {
    List<Map<String, Object>> callables = new ArrayList<>();
    for (Owner owner : ctx.index.owners) {
      if (owner.listed()) {
        owner.constructors.forEach(function -> add(callables, function));
        owner.funs.forEach(function -> add(callables, function));
      }
    }
    return callables;
  }

  private void add(List<Map<String, Object>> callables, Fun function) {
    try {
      callables.add(CallableFacts.build(ctx, function));
    } catch (StackOverflowError tooDeep) {
      failed.add(function.id());
      problems.println(
          function.owner.source.path
              + ": "
              + function.name
              + " is too deeply nested for design facts");
    }
  }
}
