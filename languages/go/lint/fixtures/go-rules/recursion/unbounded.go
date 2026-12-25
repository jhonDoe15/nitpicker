package recursion

func Unchanged(node *Node, depth int) int {
	if depth > deepest {
		return 0
	}
	return Unchanged(node.Children[0], depth) // want self-recursion
}

func NeverCompared(node *Node, depth int) int {
	if node == nil {
		return 0
	}
	return NeverCompared(node.Children[0], depth+1) // want self-recursion
}

func SetBack(node *Node, depth int) int {
	if depth > deepest {
		return 0
	}
	depth = 0
	return SetBack(node.Children[0], depth+1) // want self-recursion
}

func GoesOn(node *Node, depth int) int {
	if len(node.Children) == 0 {
		return 0
	}
	if depth > deepest {
		node.Value++
	}
	return GoesOn(node.Children[0], depth+1) // want self-recursion
}

func ComparedForSome(node *Node, depth int) int {
	if depth > deepest && node.Value > 1 {
		return 0
	}
	return ComparedForSome(node.Children[0], depth+1) // want self-recursion
}

func PastTheStack(node *Node, depth int) int {
	if depth > 1_000_000 {
		return 0
	}
	return PastTheStack(node.Children[0], depth+1) // want self-recursion
}

func LimitOfTheCaller(node *Node, depth, most int) int {
	if depth > most {
		return 0
	}
	return LimitOfTheCaller(node.Children[0], depth+1, most) // want self-recursion
}

func Factorial(number int) int {
	if number < 1 {
		return 1
	}
	return number * Factorial(number-1) // want self-recursion
}

func StartsAgain(node *Node, depth int) int {
	if depth > 5 {
		return 0
	}
	return StartsAgain(node.Children[0], depth+1) + // want self-recursion
		StartsAgain(node.Children[1], 0) // want self-recursion
}

func DropsDepth(node *Node, depth int) int {
	if depth > 5 {
		return 0
	}
	return withoutDepth(node) // want self-recursion
}

func withoutDepth(node *Node) int {
	return DropsDepth(node.Children[0], len(node.Children))
}
