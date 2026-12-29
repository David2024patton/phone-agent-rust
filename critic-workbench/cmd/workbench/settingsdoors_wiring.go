package main

// Settings doors wiring (modularity lane, Lane 8, Critic 8):
// the app aggregate satisfies the settingsdoors.Host
// interface through the accessors here, and the doors are
// built over the app on first use. The provider profile
// plumbing itself stays with the run core in provider_api.go.

import (
	"context"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/runexec"
	"criticworkbench/internal/settingsdoors"
)

// IssueAndSendCode mints and sends a sign-in code through
// the account module, under the name the settings Host
// declares.
func (a *app) IssueAndSendCode(ctx context.Context, email, purpose string) bool {
	return a.issueAndSendCode(ctx, email, purpose)
}

// CodeMailer returns the mailer sign-in codes ride.
func (a *app) CodeMailer() mailer.Mailer { return a.codeMailer() }

// MailKind returns the boot mailer kind.
func (a *app) MailKind() string { return a.mailKind }

// LoadProviderProfile reads a user's provider profile
// through the core plumbing.
func (a *app) LoadProviderProfile(ctx context.Context, userID string) (provider.Profile, bool) {
	return a.runExec().LoadProviderProfile(ctx, userID)
}

// SaveProviderProfile writes a user's provider profile
// through the core plumbing.
func (a *app) SaveProviderProfile(ctx context.Context, user auth.User, p provider.Profile) error {
	return a.runExec().SaveProviderProfile(ctx, user, p)
}

// ProviderKeySet reports whether a user's provider key is
// stored, through the core plumbing.
func (a *app) ProviderKeySet(ctx context.Context, userID string) bool {
	return a.runExec().ProviderKeySet(ctx, userID)
}

// CheckProviderEndpoint runs the endpoint guard over a
// provider profile through the core guard.
func (a *app) CheckProviderEndpoint(ctx context.Context, user auth.User, p provider.Profile) (string, bool) {
	return runexec.CheckProviderEndpoint(ctx, user, p)
}

// ProviderEndpointMessage returns the guard's refusal text.
func (a *app) ProviderEndpointMessage() string { return runexec.ProviderEndpointMessage }

// ProviderProfilesConfigured reports whether the provider
// profile store was attached at boot.
func (a *app) ProviderProfilesConfigured() bool { return runexec.ProviderProfilesConfigured() }

// settingsDoors returns the settings doors module, built
// over the app on first use.
func (a *app) settingsDoors() *settingsdoors.Service {
	if a.setd == nil {
		a.setd = settingsdoors.New(a)
	}
	return a.setd
}
