package main

import (
	"bytes"
	"encoding/json"
	"flag"
	"os"
	"os/exec"
	"regexp"
	"strings"
	"testing"

	"github.com/go-critic/go-critic/linter"
	"github.com/jhonDoe15/nitpicker/languages/go/lint/catalog"
	"github.com/jhonDoe15/nitpicker/languages/go/lint/catalog/gocritic"
	"github.com/jhonDoe15/nitpicker/languages/go/lint/rules"
	gosecanalyzers "github.com/securego/gosec/v2/analyzers"
	gosecrules "github.com/securego/gosec/v2/rules"
	"golang.org/x/tools/go/analysis"
	"golang.org/x/tools/go/analysis/passes/asmdecl"
	"golang.org/x/tools/go/analysis/passes/cgocall"
	"golang.org/x/tools/go/analysis/passes/framepointer"
	"golang.org/x/tools/go/analysis/passes/unsafeptr"
	"honnef.co/go/tools/analysis/lint"
	"honnef.co/go/tools/quickfix"
	"honnef.co/go/tools/simple"
	"honnef.co/go/tools/staticcheck"
	"honnef.co/go/tools/stylecheck"
	"honnef.co/go/tools/unused"
)

var update = flag.Bool("update", false, "rewrite the rule listing of the reference")

const listingFile = "../reference/lint-rules.json"

var sentenceEnd = regexp.MustCompile("\\.(\\s+[A-Z`]|$)")

func firstSentence(text string) string {
	paragraph, _, _ := strings.Cut(strings.TrimSpace(text), "\n\n")
	joined := strings.Join(strings.Fields(paragraph), " ")
	if end := sentenceEnd.FindStringIndex(joined); end != nil {
		return joined[:end[0]+1]
	}
	return joined
}

func listedVetAnalyzers() []*analysis.Analyzer {
	return append(vetAnalyzers(), asmdecl.Analyzer, cgocall.Analyzer, framepointer.Analyzer, unsafeptr.Analyzer)
}

func staticcheckSummaries() map[string]string {
	summaries := map[string]string{}
	sets := [][]*lint.Analyzer{
		staticcheck.Analyzers, simple.Analyzers, stylecheck.Analyzers, quickfix.Analyzers, {unused.Analyzer},
	}
	for _, set := range sets {
		for _, each := range set {
			summaries[each.Analyzer.Name] = each.Doc.Compile().Title
		}
	}
	return summaries
}

func gosecSummaries() map[string]string {
	summaries := map[string]string{}
	for id, rule := range gosecrules.Generate(false).Rules {
		summaries[id] = rule.Description
	}
	for id, analyzer := range gosecanalyzers.Generate(false).Analyzers {
		summaries[id] = analyzer.Description
	}
	return summaries
}

func reviveSummaries(t *testing.T) map[string]string {
	folder, err := exec.Command("go", "list", "-m", "-f", "{{.Dir}}", "github.com/mgechev/revive").Output()
	if err != nil {
		t.Fatal(err)
	}
	text, err := os.ReadFile(strings.TrimSpace(string(folder)) + "/RULES_DESCRIPTIONS.md")
	if err != nil {
		t.Fatal(err)
	}
	summaries := map[string]string{}
	for _, section := range strings.Split(string(text), "\n## ")[1:] {
		name, body, _ := strings.Cut(section, "\n")
		_, description, found := strings.Cut(body, "_Description_:")
		if found {
			summaries[strings.TrimSpace(name)] = firstSentence(description)
		}
	}
	return summaries
}

func gocriticSummaries(t *testing.T) map[string]string {
	if err := gocritic.Configure(); err != nil {
		t.Fatal(err)
	}
	summaries := map[string]string{}
	for _, info := range linter.GetCheckersInfo() {
		summaries[info.Name] = info.Summary
	}
	return summaries
}

func listing(t *testing.T) map[string]map[string]string {
	t.Helper()
	if err := configure(new(bool)); err != nil {
		t.Fatal(err)
	}
	docs := map[string]map[string]string{
		staticcheckTool: staticcheckSummaries(),
		gosecTool:       gosecSummaries(),
		reviveTool:      reviveSummaries(t),
		"gocritic":      gocriticSummaries(t),
		"vet":           {},
		modernizeTool:   {},
		rules.Tool:      {},
	}
	listed := map[string]map[string]string{}
	add := func(tool, rule string) {
		if listed[tool] == nil {
			listed[tool] = map[string]string{}
		}
		listed[tool][rule] = docs[tool][rule]
	}
	for _, each := range append(groups(), group{tool: "vet", analyzers: listedVetAnalyzers()}) {
		for _, analyzer := range each.analyzers {
			if disabled()[ruleName(analyzer)] {
				continue
			}
			switch checks := catalog.Checks(analyzer.Name); {
			case analyzer == gosecAnalyzer:
				for _, id := range gosecRules() {
					add(each.tool, id)
				}
			case checks != nil:
				for _, check := range checks {
					add(each.tool, check)
				}
			default:
				name := ruleName(analyzer)
				if docs[each.tool] != nil && each.tool != staticcheckTool {
					docs[each.tool][name] = firstSentence(analyzer.Doc)
				}
				add(each.tool, name)
			}
		}
	}
	for _, rule := range reviveRules() {
		add(reviveTool, rule.Name())
	}
	delete(listed[rules.Tool], "unused-option")
	return listed
}

func TestRuleListingOfTheReference(t *testing.T) {
	var written bytes.Buffer
	encoder := json.NewEncoder(&written)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	if err := encoder.Encode(listing(t)); err != nil {
		t.Fatal(err)
	}
	if *update {
		if err := os.WriteFile(listingFile, written.Bytes(), 0o644); err != nil {
			t.Fatal(err)
		}
		return
	}
	committed, err := os.ReadFile(listingFile)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(committed, written.Bytes()) {
		t.Errorf("%s is stale: run go test -run RuleListing -update in languages/go/lint", listingFile)
	}
}
