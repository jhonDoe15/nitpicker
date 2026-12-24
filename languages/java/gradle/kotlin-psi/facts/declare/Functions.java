package nitpicker.kotlinpsi.facts.declare;

import static nitpicker.kotlinpsi.syntax.Psi.annotationEntries;
import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Signatures.parameterTypes;
import static nitpicker.kotlinpsi.syntax.Signatures.typeBounds;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import nitpicker.kotlinpsi.facts.declare.signature.Forwarding;
import nitpicker.kotlinpsi.facts.declare.signature.Parameters;
import nitpicker.kotlinpsi.facts.declare.signature.Visibility;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtModifierKeywordToken;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;

public final class Functions {
  private static final String NAME = "name";
  private static final String ANNOTATIONS = "annotations";
  private static final String RECEIVER = "receiver";
  private static final String PARAMETERS = "parameters";
  private static final List<KtModifierKeywordToken> MODIFIERS =
      List.of(
          KtTokens.OVERRIDE_KEYWORD,
          KtTokens.OPEN_KEYWORD,
          KtTokens.ABSTRACT_KEYWORD,
          KtTokens.INFIX_KEYWORD,
          KtTokens.OPERATOR_KEYWORD,
          KtTokens.INLINE_KEYWORD,
          KtTokens.SUSPEND_KEYWORD,
          KtTokens.ACTUAL_KEYWORD,
          KtTokens.EXPECT_KEYWORD,
          KtTokens.LATEINIT_KEYWORD,
          KtTokens.FINAL_KEYWORD,
          KtTokens.PROTECTED_KEYWORD);

  private final FileContext context;
  private final Collected collected;
  private final Parameters parameters;
  private final Predicate<KtNamedFunction> shielded;

  public Functions(FileContext context, Collected collected, Predicate<KtNamedFunction> shielded) {
    this.context = context;
    this.collected = collected;
    this.parameters = new Parameters(context);
    this.shielded = shielded;
  }

  public Frame declare(KtNamedFunction function, @Nullable Frame frame) {
    boolean local = function.isLocal();
    Map<String, Object> declared =
        m(
            NAME,
            function.getName(),
            "line",
            context.nameLine(function),
            "owner",
            ownerOf(frame),
            "local",
            local,
            Visibility.KEY,
            local ? Visibility.PRIVATE : Visibility.effective(Visibility.of(function), frame),
            "modifiers",
            modifiers(function),
            ANNOTATIONS,
            annotationNames(function),
            "annotationEntries",
            annotationEntries(function),
            "typeParameters",
            !function.getTypeParameters().isEmpty(),
            RECEIVER,
            clip(function.getReceiverTypeReference()),
            "returnType",
            clip(function.getTypeReference()),
            PARAMETERS,
            parameters.describe(function.getValueParameters()));
    declared.putAll(bodyOf(function.getBodyExpression()));
    declared.put("typeBounds", typeBounds(function.getTypeParameters()));
    declared.put("shielded", shielded.test(function) ? Boolean.TRUE : null);
    collected.add(Kind.FUNCTIONS, declared);
    return new Frame(frame, scopeOf(function, frame));
  }

  private static Map<String, Object> scopeOf(KtNamedFunction function, @Nullable Frame frame) {
    Map<String, Object> scope =
        m(
            "k",
            Frames.FUNCTION,
            NAME,
            function.getName(),
            "topLevel",
            !function.isLocal() && Frames.nearest(frame, Frames.CLASS) == null,
            ANNOTATIONS,
            annotationNames(function),
            RECEIVER,
            clip(function.getReceiverTypeReference()),
            PARAMETERS,
            parameterTypes(function));
    if (function.getName() == null) {
      scope.putAll(FrameData.hostData(function));
    }
    return scope;
  }

  public Frame declareConstructor(KtSecondaryConstructor constructor, @Nullable Frame frame) {
    Object owner = Frames.ownerOf(frame);
    collected.add(
        Kind.FUNCTIONS,
        m(
            NAME,
            Frames.CONSTRUCTOR,
            "line",
            context.nameLine(constructor),
            "owner",
            owner == null ? "" : owner,
            "local",
            false,
            Visibility.KEY,
            Visibility.effective(Visibility.of(constructor), frame),
            "modifiers",
            List.of(),
            ANNOTATIONS,
            annotationNames(constructor),
            "annotationEntries",
            annotationEntries(constructor),
            "typeParameters",
            false,
            PARAMETERS,
            parameters.describe(constructor.getValueParameters()),
            "hasBody",
            true,
            "emptyBody",
            false));
    return new Frame(frame, m("k", Frames.FUNCTION, NAME, Frames.CONSTRUCTOR));
  }

  private static Object ownerOf(@Nullable Frame frame) {
    Frame holder = frame;
    while (holder != null && !Frames.CLASS.equals(holder.kind())) {
      if (Frames.OBJECT.equals(holder.kind())) {
        return "<anonymous>";
      }
      holder = holder.parent();
    }
    Object owner = Frames.valueOf(holder, Frames.QUALIFIED);
    return owner == null ? "" : owner;
  }

  private static List<Object> modifiers(KtNamedFunction function) {
    List<Object> names = new ArrayList<>();
    for (KtModifierKeywordToken token : MODIFIERS) {
      if (function.hasModifier(token)) {
        names.add(token.getValue());
      }
    }
    return names;
  }

  private static Map<String, Object> bodyOf(@Nullable KtExpression body) {
    if (body == null) {
      return m("hasBody", false, "emptyBody", false);
    }
    boolean block = body instanceof KtBlockExpression;
    return m(
        "hasBody",
        true,
        "emptyBody",
        body instanceof KtBlockExpression statements && statements.getStatements().isEmpty(),
        "expressionBody",
        block ? null : Boolean.TRUE,
        "returns",
        body instanceof KtNameReferenceExpression ? nameOf(body) : null,
        "forward",
        Forwarding.of(body));
  }
}
