package lifespan

import (
	"go/ast"
	"go/token"
	"go/types"

	"github.com/jhonDoe15/nitpicker/languages/go/lint/rules/support"
	"golang.org/x/tools/go/analysis"
)

func WhileCreating(pass *analysis.Pass, body *ast.BlockStmt) map[*ast.IndexExpr]bool {
	owners := freshOwners(pass, body)
	writes := map[*ast.IndexExpr]bool{}
	ast.Inspect(body, func(node ast.Node) bool {
		if unbounded(pass, node) {
			return false
		}
		switch value := node.(type) {
		case *ast.FuncLit:
			return false
		case *ast.IndexExpr:
			if owners[ownerOf(pass, value)] {
				writes[value] = true
			}
		}
		return true
	})
	return writes
}

func ownerOf(pass *analysis.Pass, index *ast.IndexExpr) types.Object {
	selector, ok := ast.Unparen(index.X).(*ast.SelectorExpr)
	if !ok {
		return nil
	}
	name, ok := ast.Unparen(selector.X).(*ast.Ident)
	if !ok {
		return nil
	}
	return pass.TypesInfo.Uses[name]
}

func freshOwners(pass *analysis.Pass, body *ast.BlockStmt) map[types.Object]bool {
	owners := map[types.Object]bool{}
	ast.Inspect(body, func(node ast.Node) bool {
		assign, ok := node.(*ast.AssignStmt)
		if !ok || len(assign.Lhs) != len(assign.Rhs) {
			return true
		}
		for index, left := range assign.Lhs {
			name, isName := left.(*ast.Ident)
			if !isName {
				continue
			}
			if assign.Tok == token.DEFINE && creates(pass, assign.Rhs[index]) && pass.TypesInfo.Defs[name] != nil {
				owners[pass.TypesInfo.Defs[name]] = true
				continue
			}
			delete(owners, pass.TypesInfo.Uses[name])
		}
		return true
	})
	return owners
}

func creates(pass *analysis.Pass, value ast.Expr) bool {
	switch made := ast.Unparen(value).(type) {
	case *ast.UnaryExpr:
		return made.Op == token.AND && creates(pass, made.X)
	case *ast.CompositeLit:
		return true
	case *ast.CallExpr:
		return support.IsBuiltin(pass.TypesInfo, made, "new")
	}
	return false
}

// unbounded says whether a loop may turn for as long as the process lives: it counts nothing, or reads a channel.
func unbounded(pass *analysis.Pass, node ast.Node) bool {
	switch loop := node.(type) {
	case *ast.ForStmt:
		return loop.Cond == nil || loop.Post == nil
	case *ast.RangeStmt:
		_, isChannel := pass.TypesInfo.TypeOf(loop.X).Underlying().(*types.Chan)
		return isChannel
	}
	return false
}
