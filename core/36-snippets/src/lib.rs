//! Module 36-snippets: user-saved prompt snippets as
//! their own store, invoked as slash commands
//! (parity KG33).
//!
//! The original keeps snippets in their own store
//! (a SnippetRepository over its own database table)
//! and resolves them in its slash command resolver,
//! after built-in commands and skills: typing a
//! snippet's slash name sends the snippet's body as
//! the message, with the words after the name filling
//! the body's `$ARG` markers. This crate is that
//! store and that resolution, in our shapes, and it
//! is deliberately not part of the skills store: a
//! snippet is the user's own saved words, not a
//! playbook, and it carries no tools, no pins, and no
//! approval weight of any kind.
//!
//! File map, one job per file:
//!
//! - `config` holds the snippets configuration,
//!   built by the shell from the named `snippets_*`
//!   settings in core/01-config. No limit lives as a
//!   literal in the store or the surfaces.
//! - `diag` holds the telemetry event names. The
//!   shell emits them through the app telemetry
//!   channel (the Beacon collector at
//!   pulse.itak.live) at the moments those things
//!   happen; the pulses carry event names and counts
//!   only, never a snippet's name or body, and this
//!   crate itself sends nothing.
//! - `model` holds one snippet record: id, name,
//!   body, the original's SnippetEntity shape.
//! - `validate` holds the validation shape, ported
//!   from the original's backup merge normalize:
//!   trim, then name and body length checks against
//!   the configured limits, with plain refusal
//!   strings for the management surface.
//! - `store` holds the store itself: one JSON file,
//!   create, edit, delete, and the name-ascending
//!   list, with the name treated as an identity
//!   because the name is the slash command.
//! - `expand` holds the slash invocation: the
//!   original's snippet branch of slash resolution,
//!   case-insensitive on the name, `$ARG` filled by
//!   the words after the name.
//! - `slash` holds the composer's snippets slash
//!   list: the menu query over the composer text,
//!   the ranked rows, and the pick decision. This is
//!   the snippets section of the slash menu; the
//!   skills section is KG32's surface and the two
//!   meet at landing (see DRIFT-0.36.91).
//!
//! One expansion path only: the shell expands at the
//! top of the composer's one send path, so expanded
//! text is indistinguishable from typed text
//! downstream, in plain chats and Code runs alike.

pub mod config;
pub mod diag;
pub mod expand;
pub mod model;
pub mod slash;
pub mod store;
pub mod validate;

pub use config::SnippetConfig;
pub use expand::{expand, Expansion};
pub use model::Snippet;
pub use slash::{menu_query, pick_insert, replace_token, slash_rows, MenuQuery, SlashRow};
pub use store::{load_store, save_store, SnippetStore};
pub use validate::normalize;
