package nitpicker.kotlinpsi.load;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtConstructorDelegationCall;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtEnumEntry;
import org.jetbrains.kotlin.psi.KtInitializerList;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;
import org.jetbrains.kotlin.psi.KtPrimaryConstructor;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;
import org.jetbrains.kotlin.psi.KtSuperTypeCallEntry;
import org.jetbrains.kotlin.psi.ValueArgument;

final class Creations {
  private Creations() {}

  static List<List<? extends ValueArgument>> of(KtClass type) {
    List<List<? extends ValueArgument>> found = new ArrayList<>();
    if (type.isEnum()) {
      for (KtDeclaration declaration : type.getDeclarations()) {
        if (declaration instanceof KtEnumEntry entry) {
          found.add(entryArguments(entry));
        }
      }
      return found;
    }
    return type.getCompanionObjects().stream()
        .flatMap(companion -> creationsIn(companion, type))
        .<List<? extends ValueArgument>>map(creation -> creation.getValueArguments())
        .toList();
  }

  static boolean reaches(
      List<List<? extends ValueArgument>> created, KtSecondaryConstructor constructor) {
    if (created.stream().anyMatch(arguments -> selects(arguments, constructor))) {
      return true;
    }
    for (KtSecondaryConstructor other :
        constructor.getContainingClassOrObject().getSecondaryConstructors()) {
      KtConstructorDelegationCall delegation = other.getDelegationCall();
      if (other != constructor
          && delegation.isCallToThis()
          && created.stream().anyMatch(arguments -> selects(arguments, other))
          && Fits.fits(delegation.getValueArguments(), constructor.getValueParameters())) {
        return true;
      }
    }
    return false;
  }

  private static boolean selects(
      List<? extends ValueArgument> arguments, KtSecondaryConstructor constructor) {
    KtPrimaryConstructor primary = constructor.getContainingClassOrObject().getPrimaryConstructor();
    return Fits.fits(arguments, constructor.getValueParameters())
        && (primary == null || !Fits.fits(arguments, primary.getValueParameters()));
  }

  private static List<? extends ValueArgument> entryArguments(KtEnumEntry entry) {
    KtInitializerList initializers = entry.getInitializerList();
    return initializers == null
        ? List.of()
        : ((KtSuperTypeCallEntry) initializers.getInitializers().get(0)).getValueArguments();
  }

  private static Stream<KtCallExpression> eagerCalls(PsiElement scope) {
    return PsiTreeUtil.findChildrenOfType(scope, KtCallExpression.class).stream()
        .filter(call -> !(LoadTime.hasReceiver(call) || LoadTime.deferredBetween(call, scope)));
  }

  private static Stream<KtCallExpression> creationsIn(KtObjectDeclaration companion, KtClass type) {
    return companion.getDeclarations().stream()
        .filter(inner -> inner instanceof KtProperty || inner instanceof KtClassInitializer)
        .flatMap(inner -> eagerCalls(inner))
        .flatMap(call -> creationsBy(call, type, companion));
  }

  private static Stream<KtCallExpression> creationsBy(
      KtCallExpression call, KtClass type, KtObjectDeclaration companion) {
    if (creates(call, type)) {
      return Stream.of(call);
    }
    return companion.getDeclarations().stream()
        .filter(declaration -> isFactory(declaration, call))
        .flatMap(factory -> eagerCalls(factory))
        .filter(inner -> creates(inner, type));
  }

  private static boolean creates(KtCallExpression call, KtClass type) {
    return type.getName().equals(nameOf(call.getCalleeExpression()));
  }

  private static boolean isFactory(KtDeclaration declaration, KtCallExpression call) {
    String name = nameOf(call.getCalleeExpression());
    return name != null
        && declaration instanceof KtNamedFunction function
        && name.equals(function.getName())
        && Fits.fits(call.getValueArguments(), function.getValueParameters());
  }
}
