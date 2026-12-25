package shop;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.List;

class Labelled {
    record Node(List<Node> next, boolean open) {}

    void leavesTheWork(Node start) {
        Deque<Node> queue = new ArrayDeque<>();
        queue.add(start);
        search:
        while (!queue.isEmpty()) {
            for (Node next : queue.poll().next()) {
                queue.add(next);
                if (next.open()) {
                    queue.remove(next);
                    break search;
                }
            }
        }
    }

    void leavesTheNeighbours(Node start) {
        Deque<Node> queue = new ArrayDeque<>();
        queue.add(start);
        while (!queue.isEmpty()) {
            Node node = queue.poll();
            queue.addAll(node.next());
            neighbours:
            for (Node next : node.next()) {
                assert !queue.contains(next);
                if (next.open()) {
                    queue.remove(next);
                    break neighbours;
                }
            }
        }
    }
}
