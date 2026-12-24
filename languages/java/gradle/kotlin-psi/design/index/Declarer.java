package nitpicker.kotlinpsi.design.index;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import nitpicker.kotlinpsi.design.declare.Properties;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtEnumEntry;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;
import org.jetbrains.kotlin.psi.KtSuperTypeCallEntry;
import org.jetbrains.kotlin.psi.KtSuperTypeListEntry;

final class Declarer {
  private final Index index;

  private record Pending(KtClassOrObject psi, @Nullable Owner outer) {}

  Declarer(Index index) {
    this.index = index;
  }

  void run() {
    for (Source source : index.sources) {
      declareFile(source);
    }
    for (Owner owner : index.owners) {
      Properties.aliasAccessors(owner);
    }
  }

  private void declareFile(Source source) {
    for (KtDeclaration declaration : source.psi.getDeclarations()) {
      if (declaration instanceof KtClassOrObject type) {
        types(type, source);
      } else if (declaration instanceof KtNamedFunction function) {
        topFunction(source, function);
      } else if (declaration instanceof KtProperty property && !isExtension(property)) {
        topProperty(source, property);
      }
    }
  }

  private void topFunction(Source source, KtNamedFunction declaration) {
    Owner module = index.module(source);
    Fun function = Fun.named(module, declaration);
    module.funs.add(function);
    index.addTop(source, function);
  }

  private void topProperty(Source source, KtProperty declaration) {
    Owner module = index.module(source);
    Prop prop = Properties.declare(module, declaration);
    module.props.put(prop.name, prop);
    index.addTop(source, prop);
  }

  private void types(KtClassOrObject top, Source source) {
    Deque<Pending> pending = new ArrayDeque<>();
    pending.push(new Pending(top, null));
    while (!pending.isEmpty()) {
      Pending next = pending.pop();
      if (next.psi() instanceof KtClass type && type.isAnnotation()) {
        continue;
      }
      Owner owner = new Owner(new Owner.Place(source, next.outer()), next.psi());
      index.register(owner, next.psi());
      List<KtClassOrObject> inner = members(owner, next.psi());
      for (int i = inner.size() - 1; i >= 0; i--) {
        pending.push(new Pending(inner.get(i), owner));
      }
    }
  }

  private static List<KtClassOrObject> members(Owner owner, KtClassOrObject type) {
    constructorProperties(owner, type);
    List<KtClassOrObject> inner = new ArrayList<>();
    for (KtDeclaration declaration : type.getDeclarations()) {
      if (declaration instanceof KtEnumEntry entry) {
        owner.cases.add(entry.getName());
      } else if (declaration instanceof KtClassOrObject nested) {
        inner.add(nested);
      } else {
        member(owner, declaration);
      }
    }
    primary(owner, type);
    return inner;
  }

  private static void constructorProperties(Owner owner, KtClassOrObject type) {
    for (KtParameter parameter : type.getPrimaryConstructorParameters()) {
      if (parameter.hasValOrVar()) {
        owner.props.put(parameter.getName(), new Prop(owner, parameter));
      }
    }
  }

  private static void member(Owner owner, KtDeclaration declaration) {
    if (declaration instanceof KtNamedFunction function) {
      owner.funs.add(Fun.named(owner, function));
    } else if (declaration instanceof KtProperty property && !isExtension(property)) {
      Prop prop = Properties.declare(owner, property);
      owner.props.put(prop.name, prop);
    } else if (declaration instanceof KtSecondaryConstructor constructor) {
      owner.constructors.add(Fun.secondary(owner, constructor));
    }
  }

  private static boolean isExtension(KtProperty property) {
    return property.getReceiverTypeReference() != null;
  }

  private static void primary(Owner owner, KtClassOrObject psi) {
    if (!(psi instanceof KtClass type) || type.isData() || type.isEnum() || type.isInterface()) {
      return;
    }
    List<PsiElement> roots = initializers(type);
    roots.addAll(superCalls(type));
    if (!type.getPrimaryConstructorParameters().isEmpty() || active(roots)) {
      owner.constructors.add(Fun.primary(owner, type, roots));
    }
  }

  private static List<PsiElement> superCalls(KtClass type) {
    List<PsiElement> calls = new ArrayList<>();
    for (KtSuperTypeListEntry entry : type.getSuperTypeListEntries()) {
      if (entry instanceof KtSuperTypeCallEntry) {
        calls.add(entry);
      }
    }
    return calls;
  }

  private static boolean active(List<PsiElement> roots) {
    for (PsiElement root : roots) {
      if (root instanceof KtBlockExpression
          || PsiTreeUtil.findChildOfType(root, KtCallExpression.class) != null) {
        return true;
      }
    }
    return false;
  }

  private static List<PsiElement> initializers(KtClass type) {
    List<PsiElement> roots = new ArrayList<>();
    for (KtDeclaration declaration : type.getDeclarations()) {
      PsiElement root = initializer(declaration);
      if (root != null) {
        roots.add(root);
      }
    }
    return roots;
  }

  private static @Nullable PsiElement initializer(KtDeclaration declaration) {
    if (declaration instanceof KtClassInitializer block) {
      return block.getBody();
    }
    return declaration instanceof KtProperty property && !isExtension(property)
        ? property.getDelegateExpressionOrInitializer()
        : null;
  }
}
