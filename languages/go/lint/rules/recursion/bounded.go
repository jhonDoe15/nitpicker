package recursion

import (
	"go/ast"
	"go/token"
	"go/types"

	"golang.org/x/tools/go/analysis"
)

// A cycle is followed from one parameter that may count its calls. It is bounded when each call hands that count on,
// no way around the cycle leaves it as it was, and no way around it misses a comparison with a fixed limit.
type counted struct {
	info         *types.Info
	declarations map[*types.Func]*ast.FuncDecl
	edges        []edge
}

func withoutBounded(pass *analysis.Pass, declarations map[*types.Func]*ast.FuncDecl, edges []edge) []edge {
	bounded := map[token.Pos]bool{}
	for _, cycle := range cyclesOf(edges) {
		if (counted{pass.TypesInfo, declarations, cycle}).isBounded() {
			for _, each := range cycle {
				bounded[each.at] = true
			}
		}
	}
	var left []edge
	for _, each := range edges {
		if !bounded[each.at] {
			left = append(left, each)
		}
	}
	return left
}

func cyclesOf(edges []edge) map[*types.Func][]edge {
	reach := map[*types.Func]map[*types.Func]bool{}
	reachOf := func(from *types.Func) map[*types.Func]bool {
		if reach[from] == nil {
			reach[from] = reachable(from, edges)
		}
		return reach[from]
	}
	cycles := map[*types.Func][]edge{}
	for _, each := range edges {
		if !reachOf(each.target)[each.source] {
			continue
		}
		first := each.source
		for member := range reachOf(each.source) {
			if member.Pos() < first.Pos() && reachOf(member)[each.source] {
				first = member
			}
		}
		cycles[first] = append(cycles[first], each)
	}
	return cycles
}

func (cycle counted) isBounded() bool {
	start := cycle.edges[0].source
	for _, parameter := range parametersOf(start) {
		if cycle.isBoundedFrom(start, parameter) {
			return true
		}
	}
	return false
}

func parametersOf(function *types.Func) []*types.Var {
	var found []*types.Var
	parameters := function.Signature().Params()
	for i := range parameters.Len() {
		if basic, ok := parameters.At(i).Type().Underlying().(*types.Basic); ok && basic.Info()&types.IsInteger != 0 {
			found = append(found, parameters.At(i))
		}
	}
	return found
}

type step struct{ source, target *types.Func }

func (cycle counted) isBoundedFrom(start *types.Func, parameter *types.Var) bool {
	counters := map[*types.Func]*types.Var{start: parameter}
	pending := []*types.Func{start}
	standing, unguarded := map[step]bool{}, map[step]bool{}
	for i := 0; i < len(pending); i++ {
		source := pending[i]
		counter := counters[source]
		if cycle.isChanged(source, counter) {
			return false
		}
		for _, each := range cycle.edges {
			if each.source != source {
				continue
			}
			next, grown := cycle.handedOn(each, counter)
			known := counters[each.target]
			if next == nil || known != nil && known != next {
				return false
			}
			if known == nil {
				counters[each.target] = next
				pending = append(pending, each.target)
			}
			if grown == 0 {
				standing[step{source, each.target}] = true
			}
			if !cycle.isGuarded(each, counter) {
				unguarded[step{source, each.target}] = true
			}
		}
	}
	return !hasCycle(standing) && !hasCycle(unguarded)
}

// hasCycle takes away the steps that nothing leads to until none is left, or only those of a cycle.
func hasCycle(steps map[step]bool) bool {
	for size := -1; size != len(steps); {
		size = len(steps)
		targets := map[*types.Func]bool{}
		for each := range steps {
			targets[each.target] = true
		}
		for each := range steps {
			if !targets[each.source] {
				delete(steps, each)
			}
		}
	}
	return len(steps) > 0
}

func (cycle counted) isChanged(function *types.Func, counter *types.Var) bool {
	changed := false
	names := func(expression ast.Expr) bool { return cycle.info.Uses[identifier(expression)] == counter }
	ast.Inspect(cycle.declarations[function].Body, func(node ast.Node) bool {
		switch each := node.(type) {
		case *ast.AssignStmt:
			for _, left := range each.Lhs {
				changed = changed || names(left)
			}
		case *ast.IncDecStmt:
			changed = changed || names(each.X)
		case *ast.UnaryExpr:
			changed = changed || each.Op == token.AND && names(each.X)
		case *ast.RangeStmt:
			changed = changed || each.Key != nil && names(each.Key) || each.Value != nil && names(each.Value)
		}
		return !changed
	})
	return changed
}

func identifier(expression ast.Expr) *ast.Ident {
	name, _ := ast.Unparen(expression).(*ast.Ident)
	return name
}

func (cycle counted) handedOn(each edge, counter *types.Var) (*types.Var, int64) {
	if each.call == nil || each.call.Ellipsis.IsValid() {
		return nil, 0
	}
	parameters := each.target.Signature().Params()
	if len(each.call.Args) != parameters.Len() {
		return nil, 0
	}
	var next *types.Var
	var grown int64
	for i, argument := range each.call.Args {
		by, ok := cycle.stepFrom(argument, counter)
		if !ok {
			continue
		}
		if next != nil {
			return nil, 0
		}
		next, grown = parameters.At(i), by
	}
	return next, grown
}
