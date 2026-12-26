package nitpicker.designfacts.facts;

import com.sun.source.tree.AssignmentTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompoundAssignmentTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ModifiersTree;
import com.sun.source.tree.NewArrayTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.VariableTree;
import com.sun.source.util.TreeScanner;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Set;
import nitpicker.designfacts.model.FieldInfo;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.resolve.Typer;
import nitpicker.designfacts.scope.Site;
import nitpicker.designfacts.syntax.MutableTypes;
import nitpicker.designfacts.syntax.Names;

public final class Mutability {
  private final Typer typer;

  public Mutability(Typer typer) {
    this.typer = typer;
  }

  public boolean isMutable(TypeInfo type, FieldInfo field) {
    if (!field.isFinal() && (!field.isPrivate() || replaceable(type, field))) {
      return false;
    }
    List<Tree> assigned = new ArrayList<>();
    if (field.tree.getInitializer() != null) {
      assigned.add(field.tree.getInitializer());
    }
    new Assignments(field, assigned).scan(outermost(type).tree, null);
    return !assigned.isEmpty() && assigned.stream().allMatch(value -> fresh(value, type));
  }

  private static boolean replaceable(TypeInfo type, FieldInfo field) {
    ModifiersTree modifiers = field.tree.getModifiers();
    return type.lombok().replaceable()
        || Names.hasAnnotation(modifiers, "Setter")
        || Names.hasAnnotation(modifiers, "With");
  }

  private static TypeInfo outermost(TypeInfo type) {
    TypeInfo top = type;
    while (top.outer != null) {
      top = top.outer;
    }
    return top;
  }

  private boolean fresh(Tree value, TypeInfo type) {
    Tree expression = Names.unparen(value);
    if (expression instanceof NewArrayTree) {
      return true;
    }
    if (expression instanceof NewClassTree creation && creation.getClassBody() == null) {
      String name = Names.typeText(creation.getIdentifier());
      Site site = new Site(type, type.unit, Set.of());
      TypeInfo project = typer.project.resolveTree(creation.getIdentifier(), site);
      String simple = name.substring(name.lastIndexOf('.') + 1);
      return project == null && MutableTypes.CREATED.contains(simple);
    }
    return false;
  }

  private static final class Assignments extends TreeScanner<Void, Void> {
    private final String name;
    private final ClassTree owner;
    private final List<Tree> assigned;
    private final Deque<ClassTree> classes = new ArrayDeque<>();
    private final Deque<Boolean> shadowed = new ArrayDeque<>(List.of(false));

    private Assignments(FieldInfo field, List<Tree> assigned) {
      this.name = field.name;
      this.owner = field.owner.tree;
      this.assigned = assigned;
    }

    @Override
    public Void visitClass(ClassTree tree, Void unused) {
      boolean hides = tree != owner && declaresField(tree);
      classes.push(tree);
      shadowed.push(tree != owner && (hides || shadowed.peek()));
      super.visitClass(tree, null);
      shadowed.pop();
      classes.pop();
      return null;
    }

    private boolean declaresField(ClassTree tree) {
      return tree.getMembers().stream()
          .anyMatch(member -> member instanceof VariableTree variable && declares(variable));
    }

    private boolean declares(VariableTree variable) {
      return variable.getName().contentEquals(name);
    }

    @Override
    public Void visitMethod(MethodTree tree, Void unused) {
      shadowed.push(shadowed.peek() || declaresLocal(tree));
      super.visitMethod(tree, null);
      shadowed.pop();
      return null;
    }

    private boolean declaresLocal(Tree tree) {
      boolean[] found = {false};
      new TreeScanner<Void, Void>() {
        @Override
        public Void visitVariable(VariableTree variable, Void unused) {
          found[0] |= declares(variable);
          return super.visitVariable(variable, null);
        }

        @Override
        public Void visitClass(ClassTree nested, Void unused) {
          return null;
        }
      }.scan(tree, null);
      return found[0];
    }

    @Override
    public Void visitAssignment(AssignmentTree tree, Void unused) {
      if (names(tree.getVariable())) {
        assigned.add(tree.getExpression());
      }
      return super.visitAssignment(tree, null);
    }

    @Override
    public Void visitCompoundAssignment(CompoundAssignmentTree tree, Void unused) {
      if (names(tree.getVariable())) {
        assigned.add(tree);
      }
      return super.visitCompoundAssignment(tree, null);
    }

    private boolean names(Tree variable) {
      return switch (Names.unparen(variable)) {
        case IdentifierTree identifier ->
            identifier.getName().contentEquals(name) && !shadowed.peek();
        case MemberSelectTree select ->
            select.getIdentifier().contentEquals(name)
                && Names.isThis(Names.unparen(select.getExpression()))
                && classes.peek() == owner;
        default -> false;
      };
    }
  }
}
