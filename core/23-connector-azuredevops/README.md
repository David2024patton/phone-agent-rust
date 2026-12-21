# 23-connector-azuredevops

Azure DevOps connector for AlphaAide: the connector contract,
the personal access token door, and the read-only Azure DevOps
tools.

This crate does no network work itself. Callers pass in an
`Http` implementation and the values they hold (base URL,
organization, API version, personal access token), so nothing
about an account or a server is wired into the code. There are
no write tools here: every tool in this crate only reads.

Azure DevOps calls issues work items. The tool names keep the
word "issues" so the model can find them, and the tool text
says "work items" the way Azure DevOps does.
