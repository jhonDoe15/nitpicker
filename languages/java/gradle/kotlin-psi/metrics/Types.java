package nitpicker.kotlinpsi.metrics;

import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.withoutTypeArguments;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.List;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.input.ParsedSource;
import nitpicker.kotlinpsi.syntax.Lines;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtEnumEntry;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtSuperTypeCallEntry;
import org.jetbrains.kotlin.psi.KtSuperTypeListEntry;

public final class Types {
  private static final Pattern WHITESPACE = Pattern.compile("\\s");

  private Types() {}

  public static List<Object> of(ParsedSource source) {
    Lines lines = new Lines(source.text());
    return PsiTreeUtil.findChildrenOfType(source.file(), KtClassOrObject.class).stream()
        .filter(type -> !(type instanceof KtEnumEntry || type.isLocal()))
        .<Object>map(
            type ->
                m(
                    "file",
                    source.relative(),
                    "name",
                    qualified(type),
                    "start",
                    lines.index(type.getTextOffset()) + 1,
                    "kind",
                    kindOf(type),
                    "methods",
                    methods(type),
                    "fields",
                    fields(type),
                    "extends",
                    superclass(type)))
        .toList();
  }

  private static String qualified(KtClassOrObject type) {
    Deque<String> names = new ArrayDeque<>();
    for (KtClassOrObject owner = type;
        owner != null;
        owner = PsiTreeUtil.getParentOfType(owner, KtClassOrObject.class, true)) {
      names.push(owner.getName());
    }
    return String.join(".", names);
  }

  private static long methods(KtClassOrObject type) {
    return type.getDeclarations().stream().filter(KtNamedFunction.class::isInstance).count();
  }

  private static long fields(KtClassOrObject type) {
    long parameters =
        type.getPrimaryConstructorParameters().stream().filter(KtParameter::hasValOrVar).count();
    boolean isInterface = type instanceof KtClass declared && declared.isInterface();
    long properties =
        type.getDeclarations().stream()
            .filter(member -> member instanceof KtProperty property && hasField(property))
            .count();
    return isInterface ? parameters : parameters + properties;
  }

  private static boolean hasField(KtProperty property) {
    if (property.hasModifier(KtTokens.ABSTRACT_KEYWORD)
        || property.hasModifier(KtTokens.CONST_KEYWORD)) {
      return false;
    }
    boolean computed = property.getAccessors().stream().anyMatch(KtPropertyAccessor::hasBody);
    return property.hasInitializer()
        || property.hasDelegate()
        || property.hasModifier(KtTokens.LATEINIT_KEYWORD)
        || !computed;
  }

  private static @Nullable String superclass(KtClassOrObject type) {
    String superclass = null;
    for (KtSuperTypeListEntry entry : type.getSuperTypeListEntries()) {
      if (entry instanceof KtSuperTypeCallEntry) {
        String written = withoutTypeArguments(entry.getTypeReference().getText());
        superclass = WHITESPACE.matcher(written).replaceAll("");
      }
    }
    return superclass;
  }

  private static String kindOf(KtClassOrObject type) {
    if (type instanceof KtObjectDeclaration object) {
      return object.isCompanion() ? "companion object" : "object";
    }
    KtClass declared = (KtClass) type;
    if (declared.isInterface()) {
      return "interface";
    }
    if (declared.isEnum()) {
      return "enum class";
    }
    if (declared.isData()) {
      return "data class";
    }
    return declared.isAnnotation() ? "annotation class" : "class";
  }
}
