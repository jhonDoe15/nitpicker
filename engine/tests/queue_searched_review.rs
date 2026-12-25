mod own_java_rules;

const HEAD: &str = "package shop;

import java.util.*;
import java.util.concurrent.*;
import java.util.stream.*;

class Case {
    static class Node implements Comparable<Node> {
        int id;
        int cost;
        boolean open;
        Node parent;
        List<Node> next = new ArrayList<>();
        List<Edge> edges = new ArrayList<>();

        public int compareTo(Node other) {
            return Integer.compare(cost, other.cost);
        }
    }

    record Edge(Node to, int cost) {}

    static final Comparator<Node> BY_COST = Comparator.comparingInt(node -> node.cost);

    static void use(Object value) {}

    static boolean known(Node node) {
        return node.open;
    }

";

#[test]
fn hidden_names_short_queues_and_removed_heads_are_not_reported() {
    own_java_rules::check(
        "QueueSearchedInLoop",
        HEAD,
        "reviewed",
        include_str!("queue_searched/reviewed.txt"),
    );
}
