package nitpicker.kotlinpsi.load;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;
import static nitpicker.kotlinpsi.syntax.Shapes.hostOf;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtAnnotationEntry;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtEnumEntry;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;
import org.jetbrains.kotlin.psi.KtPrimaryConstructor;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

final class LoadTime {
  private record Member(@Nullable String name, @Nullable PsiElement element) {
    private static final Member NONE = new Member(null, null);

    private Member within(PsiElement parent, PsiElement child) {
      if (isLiteral(parent)) {
        return NONE;
      }
      return name == null ? new Member(memberName(parent, child), parent) : this;
    }
  }

  private static final Set<String> INLINE =
      Set.of(
          "run",
          "let",
          "apply",
          "also",
          "with",
          "use",
          "takeIf",
          "takeUnless",
          "repeat",
          "synchronized",
          "forEach",
          "forEachIndexed",
          "onEach",
          "map",
          "mapNotNull",
          "mapIndexed",
          "mapValues",
          "mapKeys",
          "filter",
          "filterNot",
          "filterKeys",
          "filterValues",
          "flatMap",
          "associate",
          "associateBy",
          "associateWith",
          "groupBy",
          "buildList",
          "buildMap",
          "buildSet",
          "buildString",
          "sumOf",
          "any",
          "all",
          "none",
          "first",
          "firstOrNull",
          "single",
          "singleOrNull",
          "fold",
          "count",
          "sortedBy",
          "maxOf",
          "minOf",
          "partition",
          "getOrElse",
          "ifEmpty",
          "ifBlank",
          "runCatching",
          "requireNotNull",
          "checkNotNull",
          "require",
          "check");

  private static final Pattern SEQUENCE =
      Pattern.compile("\\b(?:asSequence|sequenceOf|generateSequence|sequence)\\b");

  private final Map<KtNamedFunction, Map<String, Object>> helpers = new HashMap<>();
  private final Map<KtClass, List<List<? extends ValueArgument>>> creations = new HashMap<>();

  LoadTime(KtFile file) {
    for (KtCallExpression call : PsiTreeUtil.findChildrenOfType(file, KtCallExpression.class)) {
      String name = nameOf(call.getCalleeExpression());
      if (name != null && !hasReceiver(call)) {
        addHelper(call, name);
      }
    }
  }

  private void addHelper(KtCallExpression call, String name) {
    Map<String, Object> context = walk(call, false);
    KtNamedFunction callee = context == null ? null : Callees.resolve(call, name);
    if (callee != null) {
      helpers.putIfAbsent(callee, context);
    }
  }

  @Nullable
  Map<String, Object> contextOf(PsiElement element) {
    return walk(element, true);
  }

  static String qualified(PsiElement start) {
    Deque<String> names = new ArrayDeque<>();
    for (PsiElement element = start; element != null; element = element.getParent()) {
      if (element instanceof KtClassOrObject declaration && !isLiteral(element)) {
        names.push(declaration.getName());
      }
    }
    return String.join(".", names);
  }

  static boolean hasReceiver(KtCallExpression call) {
    KtExpression receiver = receiverOf(call);
    return receiver != null && !(receiver instanceof KtThisExpression);
  }

  private static boolean isLiteral(PsiElement element) {
    return element instanceof KtObjectDeclaration declaration && declaration.isObjectLiteral();
  }

  static boolean deferredBetween(PsiElement start, PsiElement stop) {
    for (PsiElement parent = start.getParent(); parent != stop; parent = parent.getParent()) {
      if (isDeferred(parent) || parent instanceof KtNamedFunction || isLiteral(parent)) {
        return true;
      }
    }
    return false;
  }

  private @Nullable Map<String, Object> walk(PsiElement start, boolean followHelpers) {
    Member member = Member.NONE;
    PsiElement child = start;
    PsiElement parent = start.getParent();
    while (!endsMember(parent)) {
      member = member.within(parent, child);
      child = parent;
      parent = parent.getParent();
    }
    if (parent instanceof KtNamedFunction function) {
      return followHelpers ? helperContext(function) : null;
    }
    if (member.name() == null) {
      return null;
    }
    return parent instanceof KtClassOrObject owner
        ? ownerContext(owner, member)
        : m("kind", "file", "owner", "", "member", member.name());
  }

  private static boolean endsMember(PsiElement element) {
    boolean ownsMembers =
        element instanceof KtClassOrObject
            && !(element instanceof KtEnumEntry)
            && !isLiteral(element);
    return ownsMembers
        || element instanceof KtNamedFunction
        || element instanceof KtFile
        || isDeferred(element);
  }

  private @Nullable Map<String, Object> helperContext(KtNamedFunction function) {
    Map<String, Object> site = helpers.get(function);
    return site == null
        ? null
        : m(
            "kind",
            site.get("kind"),
            "owner",
            site.get("owner"),
            "member",
            function.getName() + "()",
            "site",
            site.get("member"));
  }

  private static boolean isDeferred(PsiElement element) {
    return element instanceof KtPropertyAccessor
        || element instanceof KtAnnotationEntry
        || (element instanceof KtLambdaExpression lambda && !isInline(lambda));
  }

  private static boolean isInline(KtLambdaExpression lambda) {
    KtCallExpression host = hostOf(lambda);
    return host != null && isNamed(host.getCalleeExpression(), INLINE) && !onSequence(host);
  }

  private static boolean onSequence(KtCallExpression call) {
    KtExpression receiver = receiverOf(call);
    return receiver != null && SEQUENCE.matcher(receiver.getText()).find();
  }

  private static @Nullable String memberName(PsiElement parent, PsiElement child) {
    if (parent instanceof KtProperty property) {
      return !property.isLocal() && runsAtOnce(property, child) ? property.getName() : null;
    }
    if (parent instanceof KtClassInitializer) {
      return "init";
    }
    if (parent instanceof KtSecondaryConstructor || parent instanceof KtPrimaryConstructor) {
      return "constructor";
    }
    return parent instanceof KtEnumEntry entry ? entry.getName() : null;
  }

  private static boolean runsAtOnce(KtProperty property, PsiElement part) {
    return part == property.getInitializer() || part == property.getDelegate();
  }

  private @Nullable Map<String, Object> ownerContext(KtClassOrObject owner, Member member) {
    if (owner instanceof KtObjectDeclaration declaration) {
      return context(declaration.isCompanion() ? "companion" : "object", owner, member);
    }
    KtClass type = (KtClass) owner;
    List<List<? extends ValueArgument>> created = creations.computeIfAbsent(type, Creations::of);
    boolean runs =
        member.element() instanceof KtSecondaryConstructor constructor
            ? Creations.reaches(created, constructor)
            : !created.isEmpty();
    return runs ? context(type.isEnum() ? "enum" : "singleton", owner, member) : null;
  }

  private static Map<String, Object> context(String kind, KtClassOrObject owner, Member member) {
    return m("kind", kind, "owner", qualified(owner), "member", member.name());
  }
}
