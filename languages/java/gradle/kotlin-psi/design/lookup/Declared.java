package nitpicker.kotlinpsi.design.lookup;

import java.util.List;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtDestructuringDeclaration;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtNamedDeclaration;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtWhenExpression;

public final class Declared {
  private final String name;
  private PsiElement child;
  private boolean inFunction;

  public Declared(String name, PsiElement ref) {
    this.name = name;
    this.child = ref;
  }

  public @Nullable PsiElement in(PsiElement p) {
    PsiElement found = declaredIn(p);
    child = p;
    return found;
  }

  private @Nullable PsiElement declaredIn(PsiElement p) {
    if (p instanceof KtBlockExpression) {
      return before(child);
    }
    if (p instanceof KtForExpression loop) {
      return inLoop(loop);
    }
    if (p instanceof KtFunctionLiteral literal) {
      return inLambda(literal);
    }
    if (p instanceof KtCatchClause clause) {
      return named(List.of(clause.getCatchParameter()));
    }
    return p instanceof KtWhenExpression choice ? inChoice(choice) : inDeclaration(p);
  }

  private @Nullable PsiElement inChoice(KtWhenExpression choice) {
    KtProperty subject = choice.getSubjectVariable();
    return subject == null || subject == child ? null : named(List.of(subject));
  }

  private @Nullable PsiElement inDeclaration(PsiElement p) {
    if (p instanceof KtClassOrObject type) {
      return inFunction ? null : parameter(type.getPrimaryConstructorParameters());
    }
    if (p instanceof KtDeclarationWithBody function) {
      inFunction = true;
      return parameter(function.getValueParameters());
    }
    return null;
  }

  private @Nullable PsiElement before(PsiElement statement) {
    PsiElement found = null;
    PsiElement p = statement.getPrevSibling();
    while (found == null && p != null) {
      if (p instanceof KtProperty property) {
        found = named(List.of(property));
      } else if (p instanceof KtDestructuringDeclaration destructuring) {
        found = named(destructuring.getEntries());
      }
      p = p.getPrevSibling();
    }
    return found;
  }

  private @Nullable PsiElement inLambda(KtFunctionLiteral literal) {
    List<KtParameter> parameters = literal.getValueParameters();
    if (parameters.isEmpty()) {
      return "it".equals(name) ? literal : null;
    }
    for (KtParameter parameter : parameters) {
      PsiElement found = declaredBy(parameter);
      if (found != null) {
        return found;
      }
    }
    return null;
  }

  private @Nullable PsiElement inLoop(KtForExpression loop) {
    return PsiTreeUtil.isAncestor(child, loop.getLoopRange(), false)
        ? null
        : declaredBy(loop.getLoopParameter());
  }

  private @Nullable PsiElement declaredBy(KtParameter parameter) {
    KtDestructuringDeclaration destructuring = parameter.getDestructuringDeclaration();
    return named(destructuring == null ? List.of(parameter) : destructuring.getEntries());
  }

  private @Nullable PsiElement parameter(List<KtParameter> parameters) {
    PsiElement found = named(parameters);
    return found instanceof KtParameter parameter && !parameter.hasValOrVar() ? found : null;
  }

  private @Nullable PsiElement named(List<? extends KtNamedDeclaration> declarations) {
    for (KtNamedDeclaration declaration : declarations) {
      if (name.equals(declaration.getName())) {
        return declaration;
      }
    }
    return null;
  }
}
