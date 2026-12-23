# Decision points to check when routing

A decision point is a place where a human, not the capability, makes the call. Name every one that applies to the route you recommend.

## Approvals

- A world-acting tool (writing a file, running a shell command, sending anything) asks under the approvals ladder before it runs. A skill can never grant that approval itself.
- A skill that is waiting for owner approval, or changed since it was approved, cannot load until the owner approves its current text.
- A turned-off skill loads only after the owner turns it back on in the Playbooks screen.

## Choices only the user can make

- Which account, folder, or recipient a step uses, when more than one fits.
- Whether a draft becomes a send.
- Whether a found price, time, or place is the right one.

## Irreversible steps

- Deletes, sends, payments, and anything posted publicly cannot be taken back. A route that includes one says so plainly.
- A patch to a skill changes what later runs will do. Creating or patching a skill is itself a decision point.
