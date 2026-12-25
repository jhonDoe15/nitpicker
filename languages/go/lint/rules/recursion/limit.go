package recursion

import (
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"
)

// The largest fixed depth that counts as a bound: a deeper recursion is a loop in disguise.
const maxDepth = 500

// stepFrom says how far a value lies above the counter: 0 for `depth`, 1 for `depth + 1`.
func (cycle counted) stepFrom(value ast.Expr, counter *types.Var) (int64, bool) {
	value = ast.Unparen(value)
	if name := identifier(value); name != nil {
		return 0, cycle.info.Uses[name] == counter
	}
	sum, ok := value.(*ast.BinaryExpr)
	if !ok || sum.Op != token.ADD {
		return 0, false
	}
	for _, sides := range [][2]ast.Expr{{sum.X, sum.Y}, {sum.Y, sum.X}} {
		if by, ok := cycle.number(sides[1]); ok && by > 0 && cycle.info.Uses[identifier(sides[0])] == counter {
			return by, true
		}
	}
	return 0, false
}

func (cycle counted) number(value ast.Expr) (int64, bool) {
	known := cycle.info.Types[value].Value
	if known == nil || known.Kind() != constant.Int {
		return 0, false
	}
	return constant.Int64Val(known)
}

var mirrored = map[token.Token]token.Token{
	token.GTR: token.LSS, token.GEQ: token.LEQ, token.LSS: token.GTR, token.LEQ: token.GEQ,
	token.EQL: token.EQL, token.NEQ: token.NEQ,
}

func (cycle counted) compares(test *ast.BinaryExpr, counter *types.Var, orders ...token.Token) bool {
	for _, order := range orders {
		for _, sides := range []struct {
			counter, limit ast.Expr
			order          token.Token
		}{{test.X, test.Y, order}, {test.Y, test.X, mirrored[order]}} {
			_, counts := cycle.stepFrom(sides.counter, counter)
			limit, fixed := cycle.number(sides.limit)
			if test.Op == sides.order && counts && fixed && limit <= maxDepth {
				return true
			}
		}
	}
	return false
}

// decided says whether a test is always `wanted` once the counter is past its limit.
func (cycle counted) decided(test ast.Expr, counter *types.Var, wanted bool) bool {
	switch each := ast.Unparen(test).(type) {
	case *ast.UnaryExpr:
		return each.Op == token.NOT && cycle.decided(each.X, counter, !wanted)
	case *ast.BinaryExpr:
		if wanted && each.Op == token.LOR || !wanted && each.Op == token.LAND {
			return cycle.decided(each.X, counter, wanted) || cycle.decided(each.Y, counter, wanted)
		}
		if wanted {
			return cycle.compares(each, counter, token.GTR, token.GEQ, token.NEQ)
		}
		return cycle.compares(each, counter, token.LSS, token.LEQ, token.EQL)
	}
	return false
}

// isGuarded says whether the call only runs while the counter is below its limit.
func (cycle counted) isGuarded(each edge, counter *types.Var) bool {
	path := pathTo(cycle.declarations[each.source].Body, each.call)
	for i := range len(path) - 1 {
		if cycle.isHeld(path[i], path[i+1], counter) {
			return true
		}
	}
	return false
}

func pathTo(body ast.Node, call ast.Node) []ast.Node {
	var path, found []ast.Node
	ast.Inspect(body, func(node ast.Node) bool {
		if node == nil {
			path = path[:len(path)-1]
			return true
		}
		if found != nil {
			return false
		}
		path = append(path, node)
		if node == call {
			found = append(found, path...)
		}
		return true
	})
	return found
}

func (cycle counted) isHeld(parent, child ast.Node, counter *types.Var) bool {
	switch each := parent.(type) {
	case *ast.IfStmt:
		return child == each.Body && cycle.decided(each.Cond, counter, false) ||
			child == each.Else && cycle.decided(each.Cond, counter, true)
	case *ast.BinaryExpr:
		return child == each.Y && (each.Op == token.LAND && cycle.decided(each.X, counter, false) ||
			each.Op == token.LOR && cycle.decided(each.X, counter, true))
	case *ast.BlockStmt:
		return cycle.leavesBefore(each.List, child, counter)
	case *ast.CaseClause:
		return cycle.leavesBefore(each.Body, child, counter)
	}
	return false
}

func (cycle counted) leavesBefore(statements []ast.Stmt, child ast.Node, counter *types.Var) bool {
	for _, statement := range statements {
		if statement == child {
			return false
		}
		check, ok := statement.(*ast.IfStmt)
		if ok && cycle.decided(check.Cond, counter, true) && cycle.leaves(check.Body) {
			return true
		}
	}
	return false
}

func (cycle counted) leaves(block *ast.BlockStmt) bool {
	if len(block.List) == 0 {
		return false
	}
	switch last := block.List[len(block.List)-1].(type) {
	case *ast.ReturnStmt:
		return true
	case *ast.BranchStmt:
		return last.Tok == token.BREAK || last.Tok == token.CONTINUE
	case *ast.ExprStmt:
		call, ok := last.X.(*ast.CallExpr)
		if !ok {
			return false
		}
		name := identifier(call.Fun)
		return name != nil && cycle.info.Uses[name] == types.Universe.Lookup("panic")
	}
	return false
}
