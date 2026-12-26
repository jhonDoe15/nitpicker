package nitpicker.kotlinpsi.metrics;

import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.significantRange;

import java.util.ArrayList;
import java.util.List;
import nitpicker.kotlinpsi.input.ParsedSource;
import nitpicker.kotlinpsi.syntax.Lines;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.openapi.util.TextRange;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunction;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;
import org.jetbrains.kotlin.psi.KtSuperTypeListEntry;
import org.jetbrains.kotlin.psi.KtTypeReference;

/** Walks the declarations and reports each unit with the name of its enclosing classes. */
public final class MetricsCollector {
  private enum Kind {
    DECLARATION,
    INITIALIZER,
    LAMBDA
  }

  private record Unit(KtExpression body, int parameters, boolean inline, Kind kind) {
    private static Unit declared(KtDeclarationWithBody declaration) {
      int parameters = declaration.getValueParameters().size();
      return new Unit(
          declaration.getBodyExpression(), parameters, isInline(declaration), Kind.DECLARATION);
    }

    private static Unit initializer(KtExpression body) {
      return new Unit(body, 0, false, Kind.INITIALIZER);
    }

    private static Unit lambda(KtFunction function, boolean inline) {
      int parameters = function.getValueParameters().size();
      return new Unit(function.getBodyExpression(), parameters, inline, Kind.LAMBDA);
    }
  }

  private record Place(String owner, String scope, boolean inline, @Nullable KtFunction held) {
    private static Place member(String owner, String scope) {
      return new Place(owner, scope, false, null);
    }

    private Place named(String name) {
      return new Place(owner, name, inline, null);
    }

    private Place holding(@Nullable KtFunction function) {
      return new Place(owner, scope, inline, function);
    }
  }

  private final ParsedSource source;
  private final Lines lines;
  private final List<Object> entries = new ArrayList<>();

  private MetricsCollector(ParsedSource source) {
    this.source = source;
    this.lines = new Lines(source.text());
  }

  public static List<Object> of(ParsedSource source) {
    MetricsCollector collector = new MetricsCollector(source);
    for (KtDeclaration declaration : source.file().getDeclarations()) {
      collector.declare(declaration, "");
    }
    return collector.entries;
  }

  private void declare(KtDeclaration declaration, String owner) {
    if (declaration instanceof KtClassOrObject type) {
      type(type, owner);
    } else if (declaration instanceof KtProperty property) {
      property(property, owner);
    } else if (declaration instanceof KtNamedFunction function && function.hasBody()) {
      KtTypeReference receiver = function.getReceiverTypeReference();
      String prefix = receiver == null ? "" : receiver.getText() + ".";
      callable(function, owner, prefix + function.getName());
    } else if (declaration instanceof KtSecondaryConstructor constructor
        && constructor.getBodyExpression() != null) {
      callable(constructor, owner, owner.substring(owner.lastIndexOf('.') + 1));
    }
  }

  private void callable(KtDeclarationWithBody declaration, String owner, String name) {
    String scope = join(owner, name);
    report(declaration, scope, Unit.declared(declaration));
    nested(declaration.getBodyExpression(), new Place(owner, scope, isInline(declaration), null));
    for (KtParameter parameter : declaration.getValueParameters()) {
      nested(parameter.getDefaultValue(), Place.member(owner, scope));
    }
  }

  private void initializer(KtClassInitializer initializer, String owner) {
    KtBlockExpression body = (KtBlockExpression) initializer.getBody();
    String scope = join(owner, "<init>");
    if (!body.getStatements().isEmpty()) {
      report(initializer, scope, Unit.initializer(body));
    }
    nested(body, Place.member(owner, scope));
  }

  private void property(KtProperty property, String owner) {
    for (KtPropertyAccessor accessor : property.getAccessors()) {
      if (accessor.hasBody()) {
        callable(accessor, owner, property.getName() + (accessor.isGetter() ? ".get" : ".set"));
      }
    }
    String name = join(owner, property.getName());
    KtExpression initializer = property.getInitializer();
    if (initializer != null
        && HeldFunction.of(property) == null
        && new Body(initializer).hasControlFlow()) {
      report(property, name, Unit.initializer(initializer));
    }
    value(property, Place.member(owner, name));
  }

  private void value(KtProperty property, Place place) {
    KtFunction held = HeldFunction.of(property);
    if (held != null && held.getBodyExpression() != null) {
      report(property, place.scope(), Unit.lambda(held, place.inline()));
    }
    nested(property.getInitializer(), place.holding(held));
    nested(property.getDelegateExpression(), place.holding(held));
  }

  private void type(KtClassOrObject type, String owner) {
    String qualified = join(owner, type.getName() == null ? "<anonymous>" : type.getName());
    Place place = Place.member(qualified, qualified);
    for (KtSuperTypeListEntry entry : type.getSuperTypeListEntries()) {
      nested(entry, place);
    }
    for (KtDeclaration member : type.getDeclarations()) {
      if (member instanceof KtClassInitializer initializer) {
        initializer(initializer, qualified);
      } else {
        declare(member, qualified);
      }
    }
    for (KtParameter parameter : type.getPrimaryConstructorParameters()) {
      nested(parameter.getDefaultValue(), place);
    }
  }

  private void nested(@Nullable PsiElement root, Place place) {
    if (root instanceof KtClassOrObject type) {
      type(type, place.owner());
    } else if (root instanceof KtLambdaExpression lambda) {
      function(lambda.getFunctionLiteral(), place);
    } else if (root instanceof KtNamedFunction function) {
      function(function, place);
    } else if (root instanceof KtProperty property) {
      value(property, place.named(join(place.scope(), property.getName())));
    } else if (root != null) {
      nestedIn(root, place);
    }
  }

  private void nestedIn(PsiElement parent, Place place) {
    for (PsiElement child : parent.getChildren()) {
      nested(child, place);
    }
  }

  private void function(KtFunction function, Place place) {
    if (function.getBodyExpression() == null) {
      return;
    }
    String name = place.scope();
    if (function != place.held()) {
      boolean literal = function instanceof KtFunctionLiteral;
      name = join(name, literal || function.getName() == null ? "<lambda>" : function.getName());
      PsiElement declaration = literal ? function.getParent() : function;
      report(declaration, name, Unit.lambda(function, place.inline()));
    }
    nested(function.getBodyExpression(), place.named(name));
  }

  private static String join(String owner, String name) {
    return owner.isEmpty() ? name : owner + "." + name;
  }

  private void report(PsiElement declaration, String name, Unit unit) {
    TextRange range = significantRange(declaration);
    int start = lines.index(range.getStartOffset());
    int end = lines.index(Math.max(range.getStartOffset(), range.getEndOffset() - 1));
    Body body = new Body(unit.body());
    int single = unit.body() instanceof KtBlockExpression ? 0 : 1;
    entries.add(
        m(
            "file",
            source.relative(),
            "name",
            name,
            "start",
            start + 1,
            "end",
            end + 1,
            "lines",
            end - start + 1,
            "statements",
            body.statements() + single,
            "maxControlNesting",
            body.maxNesting(),
            "parameters",
            unit.parameters(),
            "complexity",
            body.complexity(),
            "inline",
            unit.inline(),
            "initializer",
            unit.kind() == Kind.INITIALIZER,
            "lambda",
            unit.kind() == Kind.LAMBDA));
  }

  private static boolean isInline(KtDeclarationWithBody declaration) {
    return declaration.hasModifier(KtTokens.INLINE_KEYWORD)
        || (declaration instanceof KtPropertyAccessor accessor
            && accessor.getProperty().hasModifier(KtTokens.INLINE_KEYWORD));
  }
}
