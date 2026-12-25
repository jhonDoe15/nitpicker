package honesty

import (
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"
	"slices"

	"github.com/jhonDoe15/nitpicker/languages/go/lint/rules/support"
	"golang.org/x/tools/go/analysis"
)

// alwaysRuns says whether the body of a loop runs at least once whatever the code under test does.
func (check walker) alwaysRuns(statement ast.Stmt) bool {
	info := check.pass.TypesInfo
	switch each := statement.(type) {
	case *ast.ForStmt:
		if each.Cond == nil {
			return true
		}
		binary, ok := ast.Unparen(each.Cond).(*ast.BinaryExpr)
		return ok && runsOnce(binary.Op, start(info, each.Init), info.Types[binary.Y].Value)
	case *ast.RangeStmt:
		return positive(info, each.X) || hasLength(info, each.X) || check.tables.literal(info, each.X)
	}
	return false
}

func positive(info *types.Info, expression ast.Expr) bool {
	value := info.Types[expression].Value
	return value != nil && value.Kind() == constant.Int && constant.Sign(value) > 0
}

func start(info *types.Info, init ast.Stmt) constant.Value {
	assign, ok := init.(*ast.AssignStmt)
	if !ok || len(assign.Rhs) != 1 {
		return nil
	}
	return info.Types[assign.Rhs[0]].Value
}

func runsOnce(operator token.Token, first, bound constant.Value) bool {
	if first == nil || bound == nil || first.Kind() != constant.Int || bound.Kind() != constant.Int {
		return false
	}
	switch operator {
	case token.LSS, token.GTR, token.LEQ, token.GEQ:
		return constant.Compare(first, operator, bound)
	}
	return false
}

type tables map[types.Object]bool

// tableLiterals finds the names that hold a literal with entries and are never given anything else.
func tableLiterals(pass *analysis.Pass) tables {
	found, changed := tables{}, map[types.Object]bool{}
	for _, file := range pass.Files {
		ast.Inspect(file, func(node ast.Node) bool {
			found.collect(pass.TypesInfo, node)
			for _, target := range changedBy(pass.TypesInfo, node) {
				if ident, ok := ast.Unparen(target).(*ast.Ident); ok {
					changed[pass.TypesInfo.Uses[ident]] = true
				}
			}
			return true
		})
	}
	for object := range changed {
		delete(found, object)
	}
	return found
}

func (found tables) collect(info *types.Info, node ast.Node) {
	switch each := node.(type) {
	case *ast.ValueSpec:
		for index, name := range each.Names {
			if index < len(each.Values) && filled(each.Values[index]) {
				found[info.Defs[name]] = true
			}
		}
	case *ast.AssignStmt:
		for index, target := range each.Lhs {
			ident, ok := target.(*ast.Ident)
			if ok && info.Defs[ident] != nil && len(each.Lhs) == len(each.Rhs) && filled(each.Rhs[index]) {
				found[info.Defs[ident]] = true
			}
		}
	}
}

// changedBy lists what a node may leave without entries: what it assigns, points at, clears or hands to a function
// as a map, which that function can empty.
func changedBy(info *types.Info, node ast.Node) []ast.Expr {
	switch each := node.(type) {
	case *ast.AssignStmt:
		return each.Lhs
	case *ast.RangeStmt:
		return []ast.Expr{each.Key, each.Value}
	case *ast.UnaryExpr:
		if each.Op == token.AND {
			return []ast.Expr{each.X}
		}
	case *ast.CallExpr:
		return slices.DeleteFunc(slices.Clone(each.Args), func(argument ast.Expr) bool {
			_, isMap := info.TypeOf(argument).Underlying().(*types.Map)
			return !isMap || support.IsBuiltin(info, each, "len")
		})
	}
	return nil
}

func hasLength(info *types.Info, expression ast.Expr) bool {
	array, ok := info.Types[expression].Type.Underlying().(*types.Array)
	return ok && array.Len() > 0
}

func filled(expression ast.Expr) bool {
	literal, ok := ast.Unparen(expression).(*ast.CompositeLit)
	return ok && len(literal.Elts) > 0
}

func (found tables) literal(info *types.Info, expression ast.Expr) bool {
	if filled(expression) {
		return true
	}
	ident, ok := ast.Unparen(expression).(*ast.Ident)
	return ok && found[info.Uses[ident]]
}
