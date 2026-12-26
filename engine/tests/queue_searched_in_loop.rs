mod own_java_rules;

const RULE: &str = "QueueSearchedInLoop";
const MESSAGE: &str = "This call compares the element with everything that waits in the queue, on every turn of a loop that takes from the queue and adds to it, so the time grows with the square of the queue. To know what waits, keep a HashSet beside the queue (a HashMap with a count when an element can wait twice) and update it with every offer and poll. To move an element in a PriorityQueue, leave the old entry, offer a new entry object with the new priority, and skip an outdated entry when it is polled. An exception fits only for a queue that always stays short.";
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
fn a_growing_queue_searched_while_it_is_worked_off_is_reported() {
    own_java_rules::check(RULE, HEAD, "reported", include_str!("queue_searched/reported.txt"));
}

#[test]
fn a_queue_that_is_limited_or_does_not_grow_is_left_alone() {
    own_java_rules::check(RULE, HEAD, "short", include_str!("queue_searched/short.txt"));
}

#[test]
fn heads_other_classes_and_searches_that_run_late_or_once_are_left_alone() {
    own_java_rules::check(RULE, HEAD, "silent", include_str!("queue_searched/silent.txt"));
}

#[test]
fn larger_classes_report_only_the_search_of_the_growing_queue() {
    own_java_rules::check(RULE, HEAD, "realistic", include_str!("queue_searched/realistic.txt"));
}

#[test]
fn a_queue_is_not_told_to_become_a_set() {
    let unmarked = include_str!("queue_searched/reported.txt").replace(" // reported", "");
    own_java_rules::check("ListUsedAsSet", HEAD, "queues", &unmarked);
}

#[test]
fn the_message_names_both_ways_out() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../languages/java/gradle/pmd-main-ruleset.xml"
    );
    let ruleset = std::fs::read_to_string(file).expect("ruleset");
    let rule = ruleset.split(&format!("<rule name=\"{RULE}\"")).nth(1).expect("rule");
    assert_eq!(
        rule.split("message=\"").nth(1).and_then(|text| text.split('"').next()),
        Some(MESSAGE)
    );
}
