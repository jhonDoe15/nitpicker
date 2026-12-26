package nitpicker.designfacts.facts;

import com.sun.source.tree.BlockTree;
import com.sun.source.tree.ExpressionStatementTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.ReturnTree;
import com.sun.source.tree.Tree;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.Ty;
import nitpicker.designfacts.resolve.Typer;
import nitpicker.designfacts.scan.Body;
import nitpicker.designfacts.scan.BodyScanner;
import nitpicker.designfacts.scan.Usage;
import nitpicker.designfacts.scope.Ctx;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;
import nitpicker.designfacts.syntax.Refusals;

public final class CallableFacts {
  private final Typer typer;
  private final Surface surface;

  public CallableFacts(Typer typer, Surface surface) {
    this.typer = typer;
    this.surface = surface;
  }

  public Map<String, Object> build(MethodInfo method) {
    Ctx ctx = Ctx.forMethod(method);
    Body body = new Body();
    List<Map<String, Object>> params = parameters(method, ctx, body);
    BlockTree block = method.body();
    if (method.tree != null && block != null) {
      new BodyScanner(new Usage(body, typer, ctx), method.tree, block).run();
    }
    Map<String, Object> map = header(method);
    map.put("params", params);
    map.put("returns", returns(method, ctx));
    map.put("generics", generics(method));
    map.put("forward", forward(method, ctx));
    putBody(map, method, body);
    return map;
  }

  private static void putBody(Map<String, Object> map, MethodInfo method, Body body) {
    map.put("calls", calls(body));
    map.put("paramUses", uses(body));
    map.put("ownFields", body.ownFields.isEmpty() ? null : List.copyOf(body.ownFields));
    map.put("returnsField", method.tree == null ? method.accessorField() : body.returnsField());
    map.put("decisions", body.decisions);
    map.put("reads", reads(body));
    map.put("references", references(body));
  }

  private Map<String, Object> header(MethodInfo method) {
    Map<String, Object> map = new LinkedHashMap<>();
    map.put("id", method.id());
    map.put("file", method.owner.unit.file);
    map.put("name", method.displayName());
    map.put("line", method.line);
    map.put("kind", method.kind());
    map.put("owner", method.owner.id());
    map.put("exported", surface.exported(method));
    map.put("packaged", surface.packaged(method) ? Boolean.TRUE : null);
    map.put("entry", surface.entry(method) ? Boolean.TRUE : null);
    map.put("refuses", Refusals.refuses(method.body()) ? Boolean.TRUE : null);
    return map;
  }

  private static @Nullable List<String> references(Body body) {
    Set<String> ids = new TreeSet<>();
    for (MethodInfo target : body.references) {
      ids.add(target.id());
    }
    return ids.isEmpty() ? null : List.copyOf(ids);
  }

  private List<Map<String, Object>> parameters(MethodInfo method, Ctx ctx, Body body) {
    List<Map<String, Object>> params = new ArrayList<>();
    for (int index = 0; index < method.params.size(); index++) {
      MethodInfo.Param param = method.params.get(index);
      Ty ty = typer.tyOf(param.type(), ctx);
      ctx.declareParameter(param.name(), ty, index);
      params.add(parameter(param, ty));
      if (ty.type() != null && ty.type().isAsked()) {
        body.uses.put(index, Body.Use.of(method, index));
      }
    }
    return params;
  }

  private static Map<String, Object> parameter(MethodInfo.Param param, Ty ty) {
    Map<String, Object> entry = new LinkedHashMap<>();
    entry.put("name", param.name());
    entry.put("type", ty.render());
    entry.put("variadic", param.varargs() ? Boolean.TRUE : null);
    return entry;
  }

  private static @Nullable String generics(MethodInfo method) {
    List<String> written = new ArrayList<>();
    method.params.forEach(param -> written.add(written(param.type())));
    written.add(written(method.returnType));
    String joined = String.join(";", written);
    return joined.contains("<") ? joined : null;
  }

  private static String written(@Nullable Tree type) {
    return type == null ? "" : Names.writtenText(type);
  }

  private @Nullable String returns(MethodInfo method, Ctx ctx) {
    return method.returnType == null ? null : typer.tyOf(method.returnType, ctx).render();
  }

  private @Nullable Map<String, Object> forward(MethodInfo method, Ctx ctx) {
    MethodInvocationTree call = forwardedCall(method);
    if (call == null) {
      return null;
    }
    MethodInfo target = typer.calls.resolve(call, ctx).target();
    if (target == null) {
      return null;
    }
    List<Integer> arguments =
        call.getArguments().stream()
            .map(argument -> parameterIndex(method, Names.unparen(argument)))
            .toList();
    boolean unrelated = arguments.stream().allMatch(index -> index < 0);
    if (arguments.isEmpty() ? chained(call) : unrelated) {
      return null;
    }
    Map<String, Object> map = new LinkedHashMap<>();
    map.put("target", target.id());
    map.put("arguments", arguments);
    map.put("returned", !method.returnsVoid());
    return map;
  }

  private static @Nullable MethodInvocationTree forwardedCall(MethodInfo method) {
    BlockTree block = method.isConstructor() ? null : method.body();
    if (block == null || block.getStatements().size() != 1) {
      return null;
    }
    Tree expression =
        switch (block.getStatements().get(0)) {
          case ReturnTree returned when !method.returnsVoid() -> returned.getExpression();
          case ExpressionStatementTree plain when method.returnsVoid() -> plain.getExpression();
          default -> null;
        };
    return expression != null && Names.unparen(expression) instanceof MethodInvocationTree call
        ? call
        : null;
  }

  private static boolean chained(MethodInvocationTree call) {
    return call.getMethodSelect() instanceof MemberSelectTree select
        && Names.unwrap(select.getExpression()) instanceof MethodInvocationTree;
  }

  private static int parameterIndex(MethodInfo method, Tree argument) {
    if (!(argument instanceof IdentifierTree identifier)) {
      return -1;
    }
    for (int index = 0; index < method.params.size(); index++) {
      if (method.params.get(index).name().contentEquals(identifier.getName())) {
        return index;
      }
    }
    return -1;
  }

  private static List<Map<String, Object>> calls(Body body) {
    return body.calls.stream().map(CallableFacts::call).toList();
  }

  private static Map<String, Object> call(Body.CallFact fact) {
    Map<String, Object> map = new LinkedHashMap<>();
    map.put("target", fact.call.target().id());
    map.put("line", fact.call.line());
    map.put("receiver", fact.call.receiver());
    map.put("cleanup", fact.call.cleanup() ? Boolean.TRUE : null);
    map.put("branch", fact.call.branch().isEmpty() ? null : fact.call.branch());
    map.put("mutation", fact.mutation());
    map.put("statement", fact.call.receiver() == null ? null : fact.statement);
    return map;
  }

  private static List<Map<String, Object>> uses(Body body) {
    return body.uses.values().stream().map(CallableFacts::use).toList();
  }

  private static Map<String, Object> use(Body.Use use) {
    Map<String, Object> map = new LinkedHashMap<>();
    map.put("param", use.index);
    map.put("fields", List.copyOf(use.fields));
    map.put("forwards", forwards(use));
    map.put("opaque", use.isOpaque() ? Boolean.TRUE : null);
    return map;
  }

  private static List<Map<String, Object>> forwards(Body.Use use) {
    List<Map<String, Object>> forwards = new ArrayList<>();
    for (Body.Forward forward : use.forwards) {
      Map<String, Object> entry = new LinkedHashMap<>();
      entry.put("target", forward.target().id());
      entry.put("position", forward.position());
      forwards.add(entry);
    }
    return forwards;
  }

  private static List<Map<String, Object>> reads(Body body) {
    return body.reads.values().stream().map(CallableFacts::read).toList();
  }

  private static Map<String, Object> read(Body.Read read) {
    Map<String, Object> map = new LinkedHashMap<>();
    map.put("type", read.type.id());
    map.put("fields", List.copyOf(read.fields));
    map.put("decided", read.decided.isEmpty() ? null : List.copyOf(read.decided));
    map.put("line", read.line);
    return map;
  }
}
