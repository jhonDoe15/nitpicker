package repeats;

import java.util.HashMap;
import java.util.List;
import java.util.Map;

public class Walks {
  interface Node {
    List<Node> children();

    Node getParent();

    String text();
  }

  abstract static class TreeScanner {
    void scan(Node node) {
      for (Node child : node.children()) {
        scan(child);
      }
    }
  }

  abstract static class ASTVisitor {
    boolean visit(Node node) {
      return true;
    }
  }

  static class Folding extends TreeScanner {
    private final StringBuilder out = new StringBuilder();

    void visitBinary(Node node) {
      out.append(folded(node));
    }

    private String folded(Node node) {
      StringBuilder text = new StringBuilder(node.text());
      for (Node child : node.children()) {
        text.append(folded(child));
      }
      return text.toString();
    }
  }

  static class Counting extends ASTVisitor {
    int total;

    @Override
    boolean visit(Node node) {
      total += size(node);
      return true;
    }

    private int size(Node node) {
      int count = 1;
      for (Node child : node.children()) {
        count += this.size(child);
      }
      return count;
    }
  }

  static class OutermostOnly extends TreeScanner {
    void visitBinary(Node node) {
      if (node.getParent() != null && node.getParent().text().equals("+")) {
        return;
      }
      System.out.println(folded(node));
    }

    private String folded(Node node) {
      StringBuilder text = new StringBuilder(node.text());
      for (Node child : node.children()) {
        text.append(folded(child));
      }
      return text.toString();
    }
  }

  static class Memoized extends TreeScanner {
    private final Map<Node, Integer> sizes = new HashMap<>();

    void visitBinary(Node node) {
      System.out.println(size(node));
    }

    private int size(Node node) {
      Integer known = sizes.get(node);
      if (known != null) {
        return known;
      }
      int count = 1;
      for (Node child : node.children()) {
        count += size(child);
      }
      sizes.put(node, count);
      return count;
    }
  }

  static class Stopping extends ASTVisitor {
    @Override
    boolean visit(Node node) {
      System.out.println(size(node));
      return false;
    }

    private int size(Node node) {
      int count = 1;
      for (Node child : node.children()) {
        count += size(child);
      }
      return count;
    }
  }

  static class NotRecursive extends TreeScanner {
    void visitBinary(Node node) {
      System.out.println(label(node));
    }

    private String label(Node node) {
      return node.text().trim();
    }
  }

  static class Depths extends TreeScanner {
    int deepest;

    void visitBinary(Node node) {
      int depth = 0;
      Node current = node;
      while (current != null) {
        depth++;
        current = current.getParent();
      }
      deepest = Math.max(deepest, depth);
    }

    void visitUnary(Node node) {
      int depth = 0;
      for (Node up = node.getParent(); up != null; up = up.getParent()) {
        depth++;
      }
      deepest = Math.max(deepest, depth);
    }

    void visitCall(Node node) {
      Node current = node;
      while (current != null) {
        if (current.text().equals("method")) {
          break;
        }
        current = current.getParent();
      }
    }

    void visitName(Node node) {
      Node current = node;
      while (current != null && !current.text().equals("class")) {
        current = current.getParent();
      }
    }
  }

  static class PlainHelper {
    void visitBinary(Node node) {
      System.out.println(size(node));
    }

    private int size(Node node) {
      int count = 1;
      for (Node child : node.children()) {
        count += size(child);
      }
      return count;
    }

    int depth(Node node) {
      int depth = 0;
      Node current = node;
      while (current != null) {
        depth++;
        current = current.getParent();
      }
      return depth;
    }
  }

  static TreeScanner anonymous() {
    return new TreeScanner() {
      void visitBinary(Node node) {
        System.out.println(count(node));
      }

      int count(Node node) {
        int total = 1;
        for (Node child : node.children()) {
          total += count(child);
        }
        return total;
      }
    };
  }

  abstract static class ActionListener {}

  static class Menu extends ActionListener {
    void exitApplication(Node node) {
      System.out.println(size(node));
    }

    private int size(Node node) {
      int count = 1;
      for (Node child : node.children()) {
        count += size(child);
      }
      return count;
    }
  }

  static class Counters extends TreeScanner {
    void visitBinary(Node node) {
      drain(node, 3);
      System.out.println(gcd(node.text().length(), 3));
    }

    private void drain(Node node, int left) {
      if (left > 0) {
        drain(node, left - 1);
      }
    }

    private int gcd(int a, int b) {
      return b == 0 ? a : gcd(b, a % b);
    }
  }

  static class Lambdas extends ASTVisitor {
    @Override
    boolean visit(Node node) {
      node.children().removeIf(child -> {
        return false;
      });
      System.out.println(size(node));
      return true;
    }

    private int size(Node node) {
      return 1 + node.children().stream().mapToInt(child -> size(child)).sum();
    }
  }

  static class Leaving extends TreeScanner {
    void leave(Node node) {
      System.out.println(depth((Node) node));
    }

    private int depth(Node node) {
      Node first = node.children().get(0);
      return first == null ? 1 : 1 + depth(first);
    }
  }
}
