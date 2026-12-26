package nitpicker.kotlinpsi.facts.declare;

import static nitpicker.kotlinpsi.syntax.Psi.annotationEntries;
import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.Set;
import nitpicker.kotlinpsi.bodies.Initializers;
import nitpicker.kotlinpsi.bodies.Reads;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;

public final class Properties {
  private static final Set<String> BACKING_FIELD = Set.of("field");

  private final FileContext context;
  private final Collected collected;
  private final Reads reads;

  public Properties(FileContext context, Collected collected, Reads reads) {
    this.context = context;
    this.collected = collected;
    this.reads = reads;
  }

  public void declare(KtProperty property, @Nullable Frame frame) {
    if (property.isTopLevel()) {
      declareGlobal(property);
    } else if (frame != null && Frames.CLASS.equals(frame.kind())) {
      declareMember(property, frame);
    }
  }

  private void declareGlobal(KtProperty property) {
    collected.add(
        Kind.GLOBALS,
        m(
            "name",
            property.getName(),
            "line",
            context.nameLine(property),
            "type",
            clip(property.getTypeReference()),
            "initializer",
            Initializers.callee(property),
            "literalText",
            Initializers.literalText(property)));
  }

  private void declareMember(KtProperty property, Frame owner) {
    collected.add(
        Kind.PROPERTIES,
        m(
            "name",
            property.getName(),
            "line",
            context.nameLine(property),
            "owner",
            owner.data().get(Frames.QUALIFIED),
            "type",
            clip(property.getTypeReference()),
            "var",
            property.isVar(),
            "lateinit",
            property.hasModifier(KtTokens.LATEINIT_KEYWORD),
            "delegated",
            property.hasDelegate(),
            "computed",
            isComputed(property) ? Boolean.TRUE : null,
            "annotations",
            annotationNames(property),
            "annotationEntries",
            annotationEntries(property),
            "initializer",
            Initializers.callee(property),
            "argument",
            Initializers.argument(property),
            "literal",
            Initializers.literal(property),
            "spread",
            Initializers.spreads(property),
            "literalText",
            Initializers.literalText(property),
            "abstract",
            isAbstract(property) ? Boolean.TRUE : null,
            "initializerQualifier",
            Initializers.qualifier(property.getInitializer()),
            "initializerTypeArguments",
            Initializers.typeArguments(property.getInitializer()),
            "reads",
            reads.of(property.getDelegateExpressionOrInitializer()),
            "origin",
            Initializers.origin(Initializers.valueOf(property))));
  }

  private static boolean isAbstract(KtProperty property) {
    return property.hasModifier(KtTokens.ABSTRACT_KEYWORD)
        || (PsiTreeUtil.getParentOfType(property, KtClassOrObject.class) instanceof KtClass owner
            && owner.isInterface());
  }

  private static boolean isComputed(KtProperty property) {
    KtPropertyAccessor getter = property.getGetter();
    return getter != null
        && getter.hasBody()
        && !property.hasDelegateExpressionOrInitializer()
        && property.getAccessors().stream()
            .noneMatch(accessor -> Trees.mentions(accessor, BACKING_FIELD));
  }
}
