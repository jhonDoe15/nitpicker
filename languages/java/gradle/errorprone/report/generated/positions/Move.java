package nitpicker.errorprone.generated.positions;

import com.sun.source.tree.MethodTree;
import com.sun.source.tree.Tree;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;

public record Move(Tree tree, int from) {
  public static List<Move> member(Tree member, int at, Set<String> written) {
    int own = (int) TreePositions.preferred(member);
    List<Tree> sharing = parametersAt(member, own, written);
    if (!moved(member, at)) {
      TreePositions.set(member, own);
      return List.of();
    }
    List<Move> moves = new ArrayList<>(List.of(new Move(member, own)));
    for (Tree parameter : sharing) {
      if (moved(parameter, at)) {
        moves.add(new Move(parameter, own));
      } else {
        TreePositions.set(parameter, own);
      }
    }
    return moves;
  }

  private static boolean moved(Tree tree, int at) {
    long start = TreePositions.start(tree);
    TreePositions.set(tree, at);
    return TreePositions.start(tree) == start;
  }

  private static List<Tree> parametersAt(Tree member, int own, Set<String> written) {
    if (!(member instanceof MethodTree method)) {
      return List.of();
    }
    List<Tree> sharing = new ArrayList<>();
    for (Tree parameter : method.getParameters()) {
      if (!written.contains(TreePositions.key(parameter)) && TreePositions.own(parameter) == own) {
        sharing.add(parameter);
      }
    }
    return sharing;
  }

  public void undo() {
    TreePositions.set(tree, from);
  }
}
