package recursion

const deepest = 5

func LeavesPast(node *Node, depth int) int {
	if depth > deepest || node == nil {
		return 0
	}
	return LeavesPast(node.Children[0], depth+1)
}

func RunsBelow(node *Node, depth int) int {
	if depth < deepest && node != nil {
		return RunsBelow(node.Children[0], 1+depth)
	}
	return 0
}

func InBothChildren(node *Node, depth int) int {
	if depth >= deepest {
		return 0
	}
	total := 0
	for _, child := range node.Children {
		total += InBothChildren(child, depth+1)
	}
	return total
}

func ThroughAnother(node *Node, depth int) int {
	if depth > deepest {
		return 0
	}
	return another(depth, node)
}

func another(level int, node *Node) int {
	return ThroughAnother(node.Children[0], level+1)
}

func OnlyOnce(node *Node, depth int) int {
	if depth != 0 {
		return 0
	}
	return OnlyOnce(node.Children[0], depth+1)
}
