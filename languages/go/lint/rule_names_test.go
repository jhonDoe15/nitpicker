package main

import (
	"slices"

	"github.com/jhonDoe15/nitpicker/languages/go/lint/catalog"
	gosecanalyzers "github.com/securego/gosec/v2/analyzers"
	"github.com/securego/gosec/v2/rules"
)

func ruleNames() []string {
	var names []string
	for _, analyzer := range analyzers() {
		switch checks := catalog.Checks(analyzer.Name); {
		case analyzer == gosecAnalyzer:
			names = append(names, gosecRules()...)
		case checks != nil:
			names = append(names, checks...)
		default:
			names = append(names, ruleName(analyzer))
		}
	}
	return names
}

func gosecRules() []string {
	off := gosecDisabled()
	var ids []string
	for id := range rules.Generate(false).Rules {
		ids = append(ids, id)
	}
	for id := range gosecanalyzers.Generate(false).Analyzers {
		ids = append(ids, id)
	}
	return slices.Sorted(slices.Values(slices.DeleteFunc(ids, func(id string) bool { return off[id] })))
}
