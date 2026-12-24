package nitpicker.kotlinpsi.design;

import static nitpicker.kotlinpsi.design.Missing.nonEmpty;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.design.judge.Decisions;
import nitpicker.kotlinpsi.design.judge.Forwarding;
import nitpicker.kotlinpsi.design.judge.ReturnsField;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.design.walk.Walk;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtNamedDeclaration;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtTypeReference;

final class CallableFacts {
  private static final Map<String, String> ARRAYS =
      Map.of(
          "Int",
          "IntArray",
          "Long",
          "LongArray",
          "Double",
          "DoubleArray",
          "Float",
          "FloatArray",
          "Boolean",
          "BooleanArray",
          "Char",
          "CharArray",
          "Byte",
          "ByteArray",
          "Short",
          "ShortArray");

  private CallableFacts() {}

  static Map<String, Object> build(Ctx ctx, Fun function) {
    Walk.Trace trace = Walk.of(ctx, function);
    Source source = function.owner.source;
    boolean exported = !function.modifiers.hidden() && function.owner.exported();
    boolean published = ctx.library && exported && function.owner.module();
    return m(
        "id",
        function.id(),
        "file",
        source.path,
        "name",
        function.name,
        "line",
        source.line(place(function)),
        "kind",
        function.kind(),
        "owner",
        function.owner.id(),
        "exported",
        exported,
        "entry",
        Entries.of(function) ? Boolean.TRUE : null,
        "published",
        published ? Boolean.TRUE : null,
        "references",
        nonEmpty(new ArrayList<>(trace.references())),
        "params",
        params(ctx, function),
        "returns",
        returns(ctx, function),
        "forward",
        Forwarding.of(ctx, function),
        "calls",
        nonEmpty(trace.calls()),
        "paramUses",
        nonEmpty(trace.uses()),
        "ownFields",
        nonEmpty(new ArrayList<>(trace.own())),
        "returnsField",
        ReturnsField.of(ctx, function),
        "decisions",
        nonEmpty(new Decisions(ctx, function).run()),
        "reads",
        nonEmpty(trace.reads()));
  }

  private static PsiElement place(Fun function) {
    PsiElement name =
        function.psi instanceof KtNamedDeclaration named ? named.getNameIdentifier() : null;
    return name == null ? function.psi : name;
  }

  private static @Nullable List<Object> params(Ctx ctx, Fun function) {
    List<Object> params = new ArrayList<>();
    for (KtParameter parameter : function.params) {
      params.add(
          m(
              "name",
              parameter.getName(),
              "type",
              type(ctx, parameter, function.owner.source),
              "variadic",
              parameter.isVarArg() ? Boolean.TRUE : null,
              "optional",
              parameter.hasDefaultValue() ? Boolean.TRUE : null));
    }
    return nonEmpty(params);
  }

  private static @Nullable String type(Ctx ctx, KtParameter parameter, Source source) {
    KtTypeReference declared = parameter.getTypeReference();
    if (declared != null && parameter.isVarArg()) {
      return ARRAYS.getOrDefault(Ps.typeText(declared), "Array");
    }
    return ctx.names.resolve(declared, source).normalized();
  }

  private static @Nullable String returns(Ctx ctx, Fun function) {
    return ctx.names.resolve(function.returns, function.owner.source).normalized();
  }
}
