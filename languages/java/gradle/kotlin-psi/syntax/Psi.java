package nitpicker.kotlinpsi.syntax;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;
import org.jetbrains.kotlin.com.intellij.lang.ASTNode;
import org.jetbrains.kotlin.com.intellij.openapi.util.TextRange;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtAnnotated;
import org.jetbrains.kotlin.psi.KtAnnotationEntry;
import org.jetbrains.kotlin.psi.KtAnnotationUseSiteTarget;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtSimpleNameExpression;
import org.jetbrains.kotlin.psi.ValueArgument;
import org.jetbrains.kotlin.psi.ValueArgumentName;

public final class Psi {
  private static final int TEXT_LIMIT = 200;
  private static final Pattern WHITESPACE = Pattern.compile("\\s+");
  private static final Pattern TYPE_ARGUMENTS = Pattern.compile("<.*");

  private Psi() {}

  public static Map<String, Object> m(@Nullable Object... pairs) {
    Map<String, Object> map = new LinkedHashMap<>();
    for (int i = 0; i < pairs.length; i += 2) {
      map.put((String) pairs[i], pairs[i + 1]);
    }
    return map;
  }

  public static String clip(String text, int limit) {
    String flat = WHITESPACE.matcher(text).replaceAll(" ").trim();
    if (flat.length() <= limit) {
      return flat;
    }
    boolean insidePair = Character.isHighSurrogate(flat.charAt(limit - 1));
    return flat.substring(0, insidePair ? limit - 1 : limit);
  }

  public static @Nullable String clip(@Nullable PsiElement element) {
    return element == null ? null : textOf(element);
  }

  public static String textOf(PsiElement element) {
    return clip(element.getText(), TEXT_LIMIT);
  }

  public static String withoutTypeArguments(String text) {
    return TYPE_ARGUMENTS.matcher(text).replaceAll("");
  }

  public static @Nullable String nameOf(@Nullable PsiElement element) {
    return element instanceof KtSimpleNameExpression name ? name.getReferencedName() : null;
  }

  public static boolean isNamed(@Nullable PsiElement element, Set<String> names) {
    String name = nameOf(element);
    return name != null && names.contains(name);
  }

  public static @Nullable KtExpression receiverOf(KtExpression selector) {
    return selector.getParent() instanceof KtQualifiedExpression qualified
            && qualified.getSelectorExpression() == selector
        ? qualified.getReceiverExpression()
        : null;
  }

  public static TextRange significantRange(PsiElement element) {
    ASTNode first = element.getNode().getFirstChildNode();
    while (first != null && isBlank(first)) {
      first = first.getTreeNext();
    }
    if (first == null) {
      return element.getTextRange();
    }
    ASTNode last = element.getNode().getLastChildNode();
    while (isBlank(last)) {
      last = last.getTreePrev();
    }
    return new TextRange(first.getStartOffset(), last.getTextRange().getEndOffset());
  }

  private static boolean isBlank(ASTNode node) {
    return KtTokens.WHITESPACES.contains(node.getElementType())
        || KtTokens.COMMENTS.contains(node.getElementType());
  }

  public static List<PsiElement> childrenReversed(PsiElement element) {
    List<PsiElement> children = new ArrayList<>(Arrays.asList(element.getChildren()));
    Collections.reverse(children);
    return children;
  }

  public static List<String> annotationNames(KtAnnotated annotated) {
    List<String> names = new ArrayList<>();
    for (KtAnnotationEntry entry : annotated.getAnnotationEntries()) {
      names.add(entry.getShortName().asString());
    }
    return names;
  }

  public static List<Object> annotationTexts(KtAnnotated annotated) {
    List<Object> texts = new ArrayList<>();
    for (KtAnnotationEntry entry : annotated.getAnnotationEntries()) {
      texts.add(
          m(
              "name", entry.getShortName().asString(),
              "arguments", annotationArguments(entry),
              "type", withoutTypeArguments(entry.getTypeReference().getText()),
              "target", targetOf(entry)));
    }
    return texts;
  }

  public static @Nullable List<Object> annotationEntries(KtAnnotated annotated) {
    List<Object> texts = annotationTexts(annotated);
    return texts.isEmpty() ? null : texts;
  }

  private static @Nullable String targetOf(KtAnnotationEntry entry) {
    KtAnnotationUseSiteTarget target = entry.getUseSiteTarget();
    return target == null ? null : target.getAnnotationUseSiteTarget().getRenderName();
  }

  private static List<Object> annotationArguments(KtAnnotationEntry entry) {
    List<Object> list = new ArrayList<>();
    for (ValueArgument argument : entry.getValueArguments()) {
      KtExpression value = argument.getArgumentExpression();
      list.add(
          m(
              "name",
              argumentName(argument),
              "text",
              value == null ? null : clip(value.getText(), Integer.MAX_VALUE)));
    }
    return list;
  }

  public static List<Object> arguments(KtCallExpression call) {
    List<Object> list = new ArrayList<>();
    for (ValueArgument argument : call.getValueArguments()) {
      list.add(argument(argument));
    }
    return list;
  }

  public static Map<String, Object> argument(ValueArgument argument) {
    return m(
        "name",
        argumentName(argument),
        "text",
        clip(argument.getArgumentExpression()),
        "spread",
        argument.getSpreadElement() != null,
        "lambda",
        argument instanceof KtLambdaArgument);
  }

  private static @Nullable String argumentName(ValueArgument argument) {
    ValueArgumentName name = argument.getArgumentName();
    return name == null ? null : name.getAsName().asString();
  }
}
