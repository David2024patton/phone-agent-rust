package provider

// reasoning.go is the reasoning resolver (TODO T-H.26
// pattern 5, from the Qwen Code study): every provider
// expresses a thinking choice in its own dialect, and this
// is the ONE place that translation happens. A run records
// its thinking choice once ("enabled" or "disabled", the
// values the run record has always carried); the resolver
// turns that choice plus the route's catalog entry into the
// wire-level instruction each client family understands:
//
//   - toggle:   thinking {"type": enabled|disabled} (MiMo)
//   - effort:   reasoning_effort none|medium (OpenAI shape)
//   - budget:   extended thinking with a token budget
//     (Anthropic shape; Gemini and Bedrock resolve here
//     too, and their clients read the same request shape
//     when they grow the field)
//   - template: a chat-template switch for local servers
//     (thinking off is the template's no-think directive)
//   - none:     the provider takes no thinking control
//
// The mapping is deliberately coarse: a binary run choice
// cannot honestly become five effort tiers. Enabled maps
// to the dialect's ordinary on state, disabled to its off
// state, and nothing finer is invented.

// ReasoningDialect names how a provider expresses thinking.
type ReasoningDialect string

const (
	ReasoningNone     ReasoningDialect = "none"
	ReasoningToggle   ReasoningDialect = "toggle"
	ReasoningEffort   ReasoningDialect = "effort"
	ReasoningBudget   ReasoningDialect = "budget"
	ReasoningTemplate ReasoningDialect = "template"
)

// ReasoningRequest is the resolved wire instruction for one
// run's thinking choice on one route. Exactly the fields of
// the entry's dialect are set; the rest stay zero, so a
// client can apply the request without re-deciding anything.
type ReasoningRequest struct {
	Dialect ReasoningDialect
	// Toggle is "enabled" or "disabled" (toggle dialect).
	Toggle string
	// Effort is the reasoning_effort tier (effort dialect):
	// "medium" for enabled, "none" for disabled.
	Effort string
	// BudgetTokens is the thinking budget (budget dialect):
	// the configured budget for enabled, 0 for disabled
	// (Disabled then carries the off state).
	BudgetTokens int
	// Disabled reports the choice was off (budget dialect
	// uses it to send an explicit disabled rather than a
	// zero budget).
	Disabled bool
	// TemplateSwitch is the chat-template directive
	// (template dialect): "/no_think" for disabled, empty
	// for enabled.
	TemplateSwitch string
	// FormatVersion versions this resolution shape, per the
	// house rule that data formats carry a version.
	FormatVersion int
}

// ReasoningFormatVersion is the current ReasoningRequest
// format version.
const ReasoningFormatVersion = 1

// ResolveReasoning translates a run's thinking choice into
// the dialect of the given catalog entry. thinking is the
// run record's value: "enabled", "disabled", or empty
// (empty reads as enabled, the panel's standing default).
// budgetTokens is the configured budget for the budget
// dialect (config.ThinkingBudgetTokens); a non-positive
// budget resolves an enabled budget request to Disabled
// rather than inventing a number, because a budget the
// operator never set must not appear on the wire.
func ResolveReasoning(e Entry, thinking string, budgetTokens int) ReasoningRequest {
	enabled := thinking != "disabled"
	req := ReasoningRequest{Dialect: e.Dialect(), FormatVersion: ReasoningFormatVersion}
	switch req.Dialect {
	case ReasoningToggle:
		if enabled {
			req.Toggle = "enabled"
		} else {
			req.Toggle = "disabled"
		}
	case ReasoningEffort:
		if enabled {
			req.Effort = "medium"
		} else {
			req.Effort = "none"
		}
	case ReasoningBudget:
		if enabled && budgetTokens > 0 {
			req.BudgetTokens = budgetTokens
		} else {
			req.Disabled = true
		}
	case ReasoningTemplate:
		if !enabled {
			req.TemplateSwitch = "/no_think"
		}
	}
	return req
}
