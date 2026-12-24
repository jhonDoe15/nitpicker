package nitpicker.errorprone.generated.positions;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.VariableTree;
import java.io.IOException;
import java.util.List;
import java.util.Set;
import nitpicker.errorprone.Parsed;
import org.junit.jupiter.api.Test;

class MoveTest {
  private static final int AWAY = 2;

  private static Tree member(String text) throws IOException {
    ClassTree type = (ClassTree) Parsed.unit("class A { " + text + " }").getTypeDecls().getFirst();
    return type.getMembers().getFirst();
  }

  @Test
  void movesAFieldAndPutsItBack() throws IOException {
    Tree field = member("int value;");
    long before = TreePositions.preferred(field);

    List<Move> moves = Move.member(field, AWAY, Set.of());

    assertEquals(AWAY, TreePositions.preferred(field));
    moves.forEach(Move::undo);
    assertEquals(before, TreePositions.preferred(field));
  }

  @Test
  void leavesAMemberThatStartsAtItsOwnPosition() throws IOException {
    Tree constructor = member("A() {}");
    long before = TreePositions.start(constructor);

    assertEquals(List.of(), Move.member(constructor, AWAY, Set.of()));
    assertEquals(before, TreePositions.start(constructor));
  }

  @Test
  void movesTheAddedParametersThatShareItsPosition() throws IOException {
    MethodTree method =
        (MethodTree) member("void set(int same, int written, int typeless, int far) {}");
    int own = (int) TreePositions.preferred(method);
    List<? extends VariableTree> parameters = method.getParameters();
    parameters.subList(0, 3).forEach(parameter -> TreePositions.set(parameter, own));
    TreePositions.set(parameters.get(2).getType(), -1);

    List<Move> moves = Move.member(method, AWAY, Set.of(TreePositions.key(parameters.get(1))));

    assertEquals(List.of(method, parameters.getFirst()), moves.stream().map(Move::tree).toList());
    assertEquals(own, TreePositions.own(parameters.get(2)));
  }
}
