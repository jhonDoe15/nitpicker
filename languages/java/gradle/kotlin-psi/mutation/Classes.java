package nitpicker.kotlinpsi.mutation;

import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.metrics.FileClasses;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.name.FqName;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassBody;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtEnumEntry;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;

final class Classes {
  private record Owner(String name, String prefix, @Nullable String staticName) {}

  private record Member(KtDeclaration declaration, Owner owner) {}

  final List<Object> entries = new ArrayList<>();
  private final Spans spans;
  private final Functions functions;

  Classes(Spans spans, Functions functions) {
    this.spans = spans;
    this.functions = functions;
  }

  void declareFile(KtFile file) {
    FqName name = file.getPackageFqName();
    String prefix = name.isRoot() ? "" : name.asString() + ".";
    List<KtDeclaration> topLevel = new ArrayList<>();
    for (KtDeclaration declaration : file.getDeclarations()) {
      if (declaration instanceof KtClassOrObject type) {
        declareAll(new Member(type, new Owner("", prefix, null)));
      } else {
        topLevel.add(declaration);
      }
    }
    if (!topLevel.isEmpty()) {
      facade(topLevel, prefix + FileClasses.codeClass(file));
    }
  }

  private void facade(List<KtDeclaration> declarations, String name) {
    entries.add(
        entry(
            name,
            m("kind", "facade", "start", 0, "headerEnd", 0, "init", false, "serializable", false),
            declarations));
    declarations.forEach(member -> declareCallable(member, new Owner(name, name, null)));
  }

  private void declareAll(Member root) {
    Deque<Member> pending = new ArrayDeque<>(List.of(root));
    while (!pending.isEmpty()) {
      Member member = pending.pop();
      if (member.declaration() instanceof KtClassOrObject type) {
        List<Member> members = declareClass(type, member.owner());
        Collections.reverse(members);
        members.forEach(pending::push);
      } else {
        declareCallable(member.declaration(), member.owner());
      }
    }
  }

  private void declareCallable(KtDeclaration declaration, Owner owner) {
    if (declaration instanceof KtNamedFunction function) {
      functions.declare(function, owner.name(), owner.staticName());
    } else if (declaration instanceof KtProperty property) {
      functions.declareAccessors(property, owner.name());
    }
  }

  private List<Member> declareClass(KtClassOrObject type, Owner owner) {
    if (type instanceof KtEnumEntry && type.getBody() == null) {
      return List.of();
    }
    String name = owner.prefix() + type.getName();
    entries.add(entry(name, header(type), withConstructorProperties(type)));
    Owner own = new Owner(name, name + "$", isCompanion(type) ? owner.name() : null);
    return type.getDeclarations().stream()
        .map(declaration -> new Member(declaration, own))
        .collect(Collectors.toCollection(ArrayList::new));
  }

  private static List<KtDeclaration> withConstructorProperties(KtClassOrObject type) {
    return Stream.concat(
            type.getDeclarations().stream(),
            type.getPrimaryConstructorParameters().stream().filter(KtParameter::hasValOrVar))
        .toList();
  }

  private Map<String, Object> header(KtClassOrObject type) {
    boolean init =
        !type.getSecondaryConstructors().isEmpty()
            || type.getDeclarations().stream().anyMatch(KtClassInitializer.class::isInstance);
    return m(
        "kind", kind(type),
        "start", spans.firstLine(type),
        "headerEnd", headerEnd(type),
        "init", init,
        "serializable", annotationNames(type).contains("Serializable"));
  }

  private int headerEnd(KtClassOrObject type) {
    KtClassBody body = type.getBody();
    return body == null ? spans.lastLine(type) : spans.startLine(body.getLBrace());
  }

  private static boolean isCompanion(KtClassOrObject type) {
    return type instanceof KtObjectDeclaration object && object.isCompanion();
  }

  private static String kind(KtClassOrObject type) {
    if (type instanceof KtObjectDeclaration) {
      return "object";
    }
    KtClass declared = (KtClass) type;
    if (declared.isData()) {
      return "data";
    }
    if (declared.hasModifier(KtTokens.VALUE_KEYWORD)
        || declared.hasModifier(KtTokens.INLINE_KEYWORD)) {
      return "value";
    }
    if (declared.isEnum()) {
      return "enum";
    }
    if (declared.isInterface()) {
      return "interface";
    }
    return declared.isAnnotation() ? "annotation" : "class";
  }

  private Map<String, Object> entry(
      String name, Map<String, Object> header, List<KtDeclaration> members) {
    Map<String, Object> entry = m("name", name);
    entry.putAll(header);
    entry.put(
        "functions",
        members.stream()
            .filter(KtNamedFunction.class::isInstance)
            .map(KtDeclaration::getName)
            .toList());
    entry.put("properties", properties(members));
    return entry;
  }

  private List<Object> properties(List<KtDeclaration> members) {
    List<Object> properties = new ArrayList<>();
    for (KtDeclaration member : members) {
      if (member instanceof KtProperty property) {
        properties.add(property(property));
      } else if (member instanceof KtParameter) {
        Map<String, Object> flags =
            m("constructor", true, "getter", false, "setter", false, "delegated", false);
        properties.add(propertyEntry(member, flags));
      }
    }
    return properties;
  }

  private Map<String, Object> property(KtProperty property) {
    KtPropertyAccessor getter = property.getGetter();
    KtPropertyAccessor setter = property.getSetter();
    return propertyEntry(
        property,
        m(
            "constructor",
            false,
            "getter",
            getter != null && getter.hasBody(),
            "setter",
            setter != null && setter.hasBody(),
            "delegated",
            property.hasDelegate()));
  }

  private Map<String, Object> propertyEntry(KtDeclaration declaration, Map<String, Object> flags) {
    Map<String, Object> entry =
        m(
            "name", declaration.getName(),
            "start", spans.firstLine(declaration),
            "end", spans.lastLineNotBeforeFirst(declaration));
    entry.putAll(flags);
    return entry;
  }
}
