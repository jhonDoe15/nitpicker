package calls

import (
	"fmt"
	"go/ast"
	"go/token"
)

func places(body *ast.BlockStmt) map[*ast.CallExpr]string {
	found := map[*ast.CallExpr]string{}
	lists := 0
	ast.Inspect(body, func(node ast.Node) bool {
		index := 0
		for _, statement := range statementsOf(node) {
			if call := step(statement); call != nil {
				found[call] = fmt.Sprintf("%d:%d", lists, index)
			}
			if _, deferred := statement.(*ast.DeferStmt); !deferred {
				index++
			}
		}
		lists++
		return true
	})
	return found
}

func statementsOf(node ast.Node) []ast.Stmt {
	switch typed := node.(type) {
	case *ast.BlockStmt:
		return typed.List
	case *ast.CaseClause:
		return typed.Body
	case *ast.CommClause:
		return typed.Body
	}
	return nil
}

func step(statement ast.Stmt) *ast.CallExpr {
	switch typed := statement.(type) {
	case *ast.ExprStmt:
		call, _ := ast.Unparen(typed.X).(*ast.CallExpr)
		return call
	case *ast.AssignStmt:
		return dropped(typed)
	case *ast.IfStmt:
		return checked(typed)
	}
	return nil
}

func dropped(statement *ast.AssignStmt) *ast.CallExpr {
	for _, target := range statement.Lhs {
		if !named(target, "_") {
			return nil
		}
	}
	call, _ := statement.Rhs[0].(*ast.CallExpr)
	if len(statement.Rhs) != 1 {
		return nil
	}
	return call
}

func checked(statement *ast.IfStmt) *ast.CallExpr {
	assign, isAssign := statement.Init.(*ast.AssignStmt)
	cond, isCompared := statement.Cond.(*ast.BinaryExpr)
	if !isAssign || !isCompared || cond.Op != token.NEQ || statement.Else != nil {
		return nil
	}
	if len(assign.Lhs) != 1 || len(assign.Rhs) != 1 || !named(cond.Y, "nil") {
		return nil
	}
	failure, isIdent := assign.Lhs[0].(*ast.Ident)
	if !isIdent || !named(cond.X, failure.Name) {
		return nil
	}
	call, _ := assign.Rhs[0].(*ast.CallExpr)
	return call
}

func named(expression ast.Expr, name string) bool {
	ident, ok := expression.(*ast.Ident)
	return ok && ident.Name == name
}
