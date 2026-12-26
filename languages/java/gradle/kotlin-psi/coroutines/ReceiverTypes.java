package nitpicker.kotlinpsi.coroutines;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;
import static nitpicker.kotlinpsi.syntax.Psi.withoutTypeArguments;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableDeclaration;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunction;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtTypeReference;

final class ReceiverTypes {
  private static final int DEPTH = 4;
  private static final String FUTURE = "java.util.concurrent.Future";
  private static final Map<String, String> RESULTS =
      Map.ofEntries(
          Map.entry("toFile", "java.io.File"),
          Map.entry("toPath", "java.nio.file.Path"),
          Map.entry("connection", "java.sql.Connection"),
          Map.entry("getConnection", "java.sql.Connection"),
          Map.entry("prepareStatement", "java.sql.PreparedStatement"),
          Map.entry("createStatement", "java.sql.Statement"),
          Map.entry("openConnection", "java.net.URLConnection"),
          Map.entry("submit", FUTURE),
          Map.entry("supplyAsync", FUTURE),
          Map.entry("runAsync", FUTURE),
          Map.entry("toFuture", FUTURE),
          Map.entry("newCall", "okhttp3.Call"));
  private static final Map<String, String> PATH_FACTORIES =
      Map.of("Paths", "java.nio.file.Path", "Path", "java.nio.file.Path");

  private static final Set<String> PATH_METHODS = Set.of("get", "of");

  private ReceiverTypes() {}

  static @Nullable String simpleOf(KtExpression expression) {
    String type = of(expression);
    return type == null ? null : type.substring(type.lastIndexOf('.') + 1);
  }

  static @Nullable String of(@Nullable KtExpression expression) {
    return of(expression, 0);
  }

  private static @Nullable String of(@Nullable KtExpression expression, int depth) {
    if (expression == null || depth > DEPTH) {
      return null;
    }
    KtExpression target = KtPsiUtil.safeDeparenthesize(expression);
    if (target instanceof KtCallExpression call) {
      return ofCall(call, null);
    }
    if (target instanceof KtQualifiedExpression qualified) {
      return ofQualified(qualified, depth);
    }
    if (target instanceof KtNameReferenceExpression name) {
      return ofName(name, depth);
    }
    return null;
  }

  private static @Nullable String ofQualified(KtQualifiedExpression qualified, int depth) {
    KtExpression selector = qualified.getSelectorExpression();
    if (selector instanceof KtCallExpression call) {
      return ofCall(call, qualified.getReceiverExpression());
    }
    String property = nameOf(selector);
    if (property == null) {
      return null;
    }
    boolean typed =
        of(qualified.getReceiverExpression(), depth + 1) != null
            || qualified.getReceiverExpression() instanceof KtNameReferenceExpression;
    return typed ? RESULTS.get(property) : null;
  }

  private static @Nullable String ofCall(KtCallExpression call, @Nullable KtExpression receiver) {
    String name = nameOf(call.getCalleeExpression());
    if (name == null) {
      return null;
    }
    if (receiver == null) {
      return Character.isUpperCase(name.charAt(0)) ? name : null;
    }
    String owner = receiver instanceof KtNameReferenceExpression ref ? nameOf(ref) : null;
    if (owner != null && PATH_FACTORIES.containsKey(owner) && PATH_METHODS.contains(name)) {
      return PATH_FACTORIES.get(owner);
    }
    return RESULTS.get(name);
  }

  private static @Nullable String ofName(KtNameReferenceExpression reference, int depth) {
    String name = reference.getReferencedName();
    for (PsiElement scope = reference.getParent(); scope != null; scope = scope.getParent()) {
      if (scope instanceof KtFunctionLiteral literal && isElementParameter(literal, name)) {
        return elementOf(literal);
      }
      KtCallableDeclaration found = declaration(scope, reference);
      if (found != null) {
        return declared(found, depth);
      }
    }
    return null;
  }

  private static @Nullable KtCallableDeclaration declaration(
      PsiElement scope, KtNameReferenceExpression use) {
    for (KtCallableDeclaration candidate : candidates(scope, use)) {
      if (use.getReferencedName().equals(candidate.getName())) {
        return candidate;
      }
    }
    return null;
  }

  private static List<KtCallableDeclaration> candidates(PsiElement scope, PsiElement use) {
    List<KtCallableDeclaration> found = new ArrayList<>();
    if (scope instanceof KtFunction function) {
      found.addAll(function.getValueParameters());
    } else if (scope instanceof KtBlockExpression block) {
      addProperties(block.getStatements(), found);
      found.removeIf(property -> property.getTextOffset() >= use.getTextOffset());
    } else if (scope instanceof KtClassOrObject klass) {
      found.addAll(klass.getPrimaryConstructorParameters());
      addProperties(klass.getDeclarations(), found);
    }
    return found;
  }

  private static void addProperties(
      List<? extends PsiElement> elements, List<KtCallableDeclaration> found) {
    for (PsiElement element : elements) {
      if (element instanceof KtProperty property) {
        found.add(property);
      }
    }
  }

  private static boolean isElementParameter(KtFunctionLiteral literal, String name) {
    List<KtParameter> parameters = literal.getValueParameters();
    if (parameters.isEmpty()) {
      return "it".equals(name);
    }
    return parameters.size() == 1
        && name.equals(parameters.get(0).getName())
        && parameters.get(0).getTypeReference() == null;
  }

  private static @Nullable String elementOf(KtFunctionLiteral literal) {
    KtCallExpression host = CoroutineScopes.directHostOf((KtLambdaExpression) literal.getParent());
    if (host == null) {
      return null;
    }
    KtExpression receiver = receiverOf(host);
    if (receiver == null
        || !InlineScopes.passesElement(host.getCalleeExpression())
        || !(KtPsiUtil.safeDeparenthesize(receiver) instanceof KtNameReferenceExpression owner)) {
      return null;
    }
    String type = writtenTypeOf(owner);
    return type == null ? null : InlineScopes.elementType(type);
  }

  private static @Nullable String writtenTypeOf(KtNameReferenceExpression use) {
    KtCallableDeclaration found = null;
    for (PsiElement scope = use; found == null && scope != null; scope = scope.getParent()) {
      found = declaration(scope, use);
    }
    KtTypeReference type = found == null ? null : found.getTypeReference();
    return type == null ? null : type.getText();
  }

  private static @Nullable String declared(KtCallableDeclaration declaration, int depth) {
    KtTypeReference type = declaration.getTypeReference();
    if (type != null) {
      return withoutTypeArguments(type.getText()).replace("?", "").trim();
    }
    return declaration instanceof KtProperty property
        ? of(property.getInitializer(), depth + 1)
        : null;
  }
}
