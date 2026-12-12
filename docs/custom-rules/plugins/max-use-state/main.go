// A React component calls useState at most four times: past that, a reducer or one state object keeps the values
// in step. A WebAssembly plugin counts, since the rule format does not. Calls inside nested functions belong to
// those functions, which are checked on their own.
package main

import (
	"strconv"

	"example.com/max-use-state/internal/nitpicker/rule/rule"
	"example.com/max-use-state/internal/nitpicker/rule/tree"
	"example.com/max-use-state/internal/nitpicker/rule/typescript"
	"go.bytecodealliance.org/cm"
)

const most = 4

type result = cm.Result[cm.List[rule.Report], cm.List[rule.Report], string]

// Kind and field names as numbers, looked up once per instance.
var (
	functions = []tree.Name{
		tree.NameOf("FunctionDeclaration"), tree.NameOf("FunctionExpression"), tree.NameOf("ArrowFunctionExpression"),
	}
	call       = tree.NameOf("CallExpression")
	declarator = tree.NameOf("VariableDeclarator")
	body       = tree.NameOf("body")
	id         = tree.NameOf("id")
)

// some gives the value of an option, nil when it has none.
func some[T any](option cm.Option[T]) *T {
	return option.Some()
}

func isFunction(kind tree.Name) bool {
	for _, function := range functions {
		if kind == function {
			return true
		}
	}
	return false
}

// usesState tells whether a call is React's useState, imported by any name or through the React namespace.
func usesState(node tree.Node) bool {
	imported := some(typescript.ImportedAs(node))
	return imported != nil && imported.Module == "react" && imported.Name == "useState"
}

// count gives the useState calls under node, leaving out nested functions. It walks with a list instead of
// recursion, because TinyGo's WebAssembly stack is small.
func count(node tree.Node) int {
	found := 0
	pending := []tree.Node{node}
	for len(pending) > 0 {
		next := pending[len(pending)-1]
		pending = pending[:len(pending)-1]
		if tree.Kind(next) == call && usesState(next) {
			found++
		}
		for _, child := range tree.Children(next).Slice() {
			if !isFunction(tree.Kind(child)) {
				pending = append(pending, child)
			}
		}
	}
	return found
}

// nameOf gives the function's name, or the variable's it is assigned to.
func nameOf(function tree.Node) string {
	if named := some(tree.Child(function, id)); named != nil {
		return tree.Text(*named)
	}
	parent := some(tree.Parent(function))
	if parent != nil && tree.Kind(*parent) == declarator {
		if named := some(tree.Child(*parent, id)); named != nil {
			return tree.Text(*named)
		}
	}
	return "this component"
}

func check(function tree.Node) result {
	reports := []rule.Report{}
	if inside := some(tree.Child(function, body)); inside != nil {
		if calls := count(*inside); calls > most {
			captures := [][2]string{{"NAME", nameOf(function)}, {"COUNT", strconv.Itoa(calls)}}
			reports = append(reports, rule.Report{Node: function, Captures: cm.ToList(captures)})
		}
	}
	return cm.OK[result](cm.ToList(reports))
}

func init() {
	rule.Exports.Check = check
}

func main() {}
