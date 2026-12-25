package support

import (
	"go/ast"

	"golang.org/x/tools/go/analysis"
)

func BodyOf(function ast.Node) *ast.BlockStmt {
	switch node := function.(type) {
	case *ast.FuncDecl:
		return node.Body
	case *ast.FuncLit:
		return node.Body
	}
	return nil
}

func RunOnBodies(check func(*analysis.Pass, *ast.BlockStmt)) func(*analysis.Pass) (any, error) {
	return func(pass *analysis.Pass) (any, error) {
		for cursor := range Root(pass).Preorder((*ast.FuncDecl)(nil), (*ast.FuncLit)(nil)) {
			if InTestFile(pass, cursor.Node()) {
				continue
			}
			if body := BodyOf(cursor.Node()); body != nil {
				check(pass, body)
			}
		}
		return nil, nil
	}
}

func LeavesEarly(body *ast.BlockStmt) bool {
	found := false
	ast.Inspect(body, func(node ast.Node) bool {
		switch statement := node.(type) {
		case *ast.ReturnStmt, *ast.BranchStmt:
			found = true
		case *ast.CallExpr:
			if ident, ok := statement.Fun.(*ast.Ident); ok && ident.Name == "panic" {
				found = true
			}
		}
		return !found
	})
	return found
}
