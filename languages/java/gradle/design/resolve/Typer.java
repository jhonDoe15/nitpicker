package nitpicker.designfacts.resolve;

import com.sun.source.tree.ArrayTypeTree;
import com.sun.source.tree.AssignmentTree;
import com.sun.source.tree.ConditionalExpressionTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.LiteralTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.tree.PrimitiveTypeTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TypeCastTree;
import java.util.List;
import nitpicker.designfacts.model.FieldInfo;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.Ty;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.scope.Ctx;
import nitpicker.designfacts.scope.Local;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;

public final class Typer {
  public final Project project;
  public final Lookup lookup;
  public final Calls calls;
  public final References references;

  public Typer(Project project, Lookup lookup) {
    this.project = project;
    this.lookup = lookup;
    this.calls = new Calls(this);
    this.references = new References(this);
  }

  public Ty tyOf(@Nullable Tree type, Ctx c) {
    return type == null || Names.isInferred(type) ? Ty.UNKNOWN : writtenType(type, c);
  }

  private Ty writtenType(Tree type, Ctx c) {
    return switch (type) {
      case PrimitiveTypeTree primitive -> Ty.text(Names.typeText(primitive));
      case ArrayTypeTree array -> Ty.text(Names.typeText(array));
      default -> {
        TypeInfo resolved = project.resolveTree(type, c.site());
        yield resolved != null ? Ty.of(resolved) : Ty.text(Names.typeText(type));
      }
    };
  }

  public Ty typeOf(@Nullable Tree tree, Ctx c) {
    if (tree == null) {
      return Ty.UNKNOWN;
    }
    Tree expression = Names.unparen(tree);
    return switch (expression) {
      case IdentifierTree identifier -> identifierType(identifier.getName().toString(), c);
      case MemberSelectTree select -> selectType(select, c);
      case MethodInvocationTree call -> returnType(calls.resolve(call, c).target());
      case NewClassTree creation -> tyOf(creation.getIdentifier(), c);
      case TypeCastTree cast -> tyOf(cast.getType(), c);
      default -> valueType(expression, c);
    };
  }

  private Ty valueType(Tree expression, Ctx c) {
    return switch (expression) {
      case AssignmentTree assignment -> typeOf(assignment.getVariable(), c);
      case ConditionalExpressionTree conditional ->
          same(
              typeOf(conditional.getTrueExpression(), c),
              typeOf(conditional.getFalseExpression(), c));
      case LiteralTree literal ->
          literal.getValue() instanceof String ? Ty.text("String") : Ty.UNKNOWN;
      default -> Ty.UNKNOWN;
    };
  }

  private static Ty same(Ty left, Ty right) {
    return left.equals(right) ? left : Ty.UNKNOWN;
  }

  private Ty returnType(@Nullable MethodInfo target) {
    return target == null ? Ty.UNKNOWN : tyOf(target.returnType, Ctx.forSignature(target));
  }

  private Ty identifierType(String name, Ctx c) {
    if ("this".equals(name)) {
      return Ty.of(c.owner);
    }
    if ("super".equals(name)) {
      project.link(c.owner);
      return c.owner.relations.superclass() == null
          ? Ty.UNKNOWN
          : Ty.of(c.owner.relations.superclass());
    }
    Local local = c.lookup(name);
    return local != null ? local.ty() : fieldType(lookup.bareField(name, c.owner));
  }

  public Ty fieldType(@Nullable FieldInfo field) {
    return field == null ? Ty.UNKNOWN : tyOf(field.tree.getType(), Ctx.forType(field.owner));
  }

  public boolean isCollaborator(FieldInfo field) {
    TypeInfo type = field.isFinal() ? fieldType(field).type() : null;
    return type != null
        && ("class".equals(type.designKind()) || "interface".equals(type.designKind()))
        && lookup.chain(type).stream().noneMatch(TypeInfo::definesEquality);
  }

  private Ty selectType(MemberSelectTree select, Ctx c) {
    String name = select.getIdentifier().toString();
    Tree base = Names.unparen(select.getExpression());
    TypeInfo named = Names.isThis(base) ? null : typeNameOf(base, c);
    if (named != null && named.isEnum() && named.cases.contains(name)) {
      return Ty.of(named);
    }
    FieldInfo field = selectedField(select, c);
    if (field != null) {
      return fieldType(field);
    }
    return "length".equals(name) && typeOf(base, c).isArray() ? Ty.text("int") : Ty.UNKNOWN;
  }

  private @Nullable FieldInfo selectedField(MemberSelectTree select, Ctx c) {
    String name = select.getIdentifier().toString();
    Tree base = Names.unparen(select.getExpression());
    if (Names.isThis(base)) {
      return lookup.field(c.owner, name);
    }
    TypeInfo named = typeNameOf(base, c);
    TypeInfo owner = named != null ? named : typeOf(base, c).type();
    return owner == null ? null : lookup.field(owner, name);
  }

  public @Nullable TypeInfo typeNameOf(Tree tree, Ctx c) {
    List<String> parts = Names.segments(Names.unparen(tree));
    if (parts.isEmpty()) {
      return null;
    }
    String first = parts.get(0);
    if (c.lookup(first) != null || lookup.bareField(first, c.owner) != null) {
      return null;
    }
    return project.resolveQualified(parts, c.site());
  }

  public @Nullable String keyOf(Tree tree, Ctx c) {
    Tree expression = Names.unwrap(tree);
    if (expression instanceof IdentifierTree identifier) {
      return identifierKey(identifier.getName().toString(), c);
    }
    boolean ownField =
        expression instanceof MemberSelectTree select
            && Names.isThis(Names.unparen(select.getExpression()))
            && lookup.field(c.owner, select.getIdentifier().toString()) != null;
    return ownField ? "this." + ((MemberSelectTree) expression).getIdentifier() : null;
  }

  private @Nullable String identifierKey(String name, Ctx c) {
    if ("this".equals(name)) {
      return name;
    }
    Local local = c.lookup(name);
    if (local != null) {
      return local.key;
    }
    FieldInfo field = lookup.bareField(name, c.owner);
    return field != null && lookup.chain(c.owner).contains(field.owner) ? "this." + name : null;
  }

  public @Nullable FieldInfo fieldRef(Tree tree, Ctx c) {
    return switch (Names.unparen(tree)) {
      case IdentifierTree identifier -> bareField(identifier.getName().toString(), c);
      case MethodInvocationTree call -> accessedField(call, c);
      case MemberSelectTree select -> selectedField(select, c);
      default -> null;
    };
  }

  private @Nullable FieldInfo bareField(String name, Ctx c) {
    return c.lookup(name) != null ? null : lookup.bareField(name, c.owner);
  }

  private @Nullable FieldInfo accessedField(MethodInvocationTree call, Ctx c) {
    MethodInfo target = calls.resolve(call, c).target();
    String accessed = target == null ? null : target.accessorField();
    return target == null || accessed == null ? null : lookup.field(target.owner, accessed);
  }
}
