# Distilled prose examples

Use these examples to identify the governing principle rather than copying them as text templates. "Balanced" preserves every load-bearing proposition with the least explanation needed at that location.

## Preserve every factual clause

**Original:** "Deleting a provider deliberately leaves the session logs intact: message records refer to a provider only by `provider_id`, so past turns keep their provider ID even after the provider is removed."

**Over-trimmed:** "Past turns keep their provider ID."

**Balanced:** "Message records refer to a provider only by `provider_id`, so deleting a provider preserves historical turns."

Preserve every proposition while removing decoration and repetition. The reference by ID and the preservation of historical turns are separate facts.

## Explicit skill scope is functional

**Over-trimmed:** "Read the sources and use judgment."

**Balanced:** "This skill provides guidance; use judgment beyond the named checks while applying documented requirements."

Keep the explicit limitation because it changes how an agent applies the workflow. Trim repeated persuasion while preserving the guardrail.

## Preserve ownership and timing

**Over-trimmed:** "The loop saves a message for each step."

**Balanced:** "Each step emits `StepStarted` before calling the model and appends its assistant message to the session log only after the reply ends, with the final content, status, and usage."

Ordering relative to the model call and the fields saved at the end are caller-visible: a client reading the tree mid-step finds no message for that step.

## Doc comments include failures

**Over-trimmed:** "Opens a JSON settings file."

**Balanced:** "Loads `path`, or starts from the default value without creating the file when it is missing. Fails with an error naming `path` when the file cannot be read or parsed, and leaves the file as it was."

Errors and their preconditions are caller-visible contract facts.

## A missing value is behavior

**Over-trimmed:** "`workdir` is optional."

**Balanced:** "A `shell` call without `workdir` starts in the session's only directory, and fails with an error listing the directories when the session has several."

What the absence does is the contract; that the field is optional is already in the type.

## Keep a concise mapping

**Over-trimmed:** "Maps errors to failures."

**Balanced:** "Returns the `Failure` the engine answered with, `requestTimeout` for an expired deadline, nothing for a request the client cancelled, and an `internal` failure with the error's message otherwise."

Keep every outcome and the fallback; let the code show how each case is detected.

## Delete reasoning transcripts entirely

**Over-detailed:** "First the handler checks whether the session is running. If it is, the next branch rejects the turn. Otherwise it starts a new turn, which is why only one turn runs at a time."

**Balanced:** No comment when the code already expresses those branches. If the guard protects a non-obvious invariant, state only that invariant at the owner: "Only one turn runs per session at a time."

Do not compress a reasoning transcript into shorter narration; remove it.

## Rationale goes to the commit body

**Over-detailed:** A code comment explaining why a generator skips a check and which alternative was rejected.

**Balanced:** No comment. The commit body states the decision and the rejected alternative; the generator's README lists the checks it does run.

## Configuration comments explain what the file cannot

**Over-detailed:** "This step installs dependencies, then runs the lint, then runs the pairing check," above steps whose names already say so.

**Balanced:** No comment, or one line where order or a workaround has a consequence: "The token generator runs before the build because Vite imports the generated CSS."

## Do not trim for word count alone

**Current:** "Each adapter translates its vendor's stream into stream events, so the loop handles text, thinking, and tool calls the same way for every API format."

**Shorter but worse:** "Adapters normalize streams."

Keep the fuller sentence unless a link or surrounding contract already lists the event kinds.

## Model-visible text is behavior

**Over-trimmed:** Rewording a `ToolSpec` description in a prose-only pass because it reads awkwardly.

**Balanced:** Leave model-visible wording unchanged in a prose-only pass and report it. Change it in a task that owns tool behavior, state the change in the commit body, and exercise it in a session against a real provider.

## State contract limitations without debt inventories

**Over-trimmed:** Omitting that `providers.json` stores API keys in plaintext, so a copy of the file exposes them.

**Over-detailed:** Listing private helpers to rename with no caller or maintainer consequence.

**Balanced:** Keep the plaintext consequence in the README or doc comment; open a GitHub issue for ordinary cleanup.
