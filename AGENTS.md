# Agent instructions

## Project rules

- Read `README.md`, `roadmaps/README.md` and the active checkpoint before editing code.
- Continue from the current version. Keep earlier checkpoints and add a file for each new development version.
- Keep the project independent of specific games.
- Use Rust, egui/eframe and SDL3. Keep platform APIs outside `joy-core`.
- Use HIDMaestro for Windows output. Do not reintroduce ViGEmBus. Keep the macOS output behind its platform adapter.
- Preserve P1, P2, Dual, Split, Quick Mute and existing configuration imports. In Split, each source control has at most one destination in the base profile or selected layer. Keep profile conditions, layers and named presets compatible with previous configuration imports.
- Keep universal input opt-in for each session. Poll only mapped desktop controls and the disarm key. Do not record key sequences. Disarm on mode, configuration or selection changes and when entering the editor. Keep the default two outputs and preserve P1/P2 profiles. Require Disable before changing the output count.
- Keep profiling independent of gameplay input. Use bounded numeric timing samples. Do not record key history. Keep adaptive active polling opt-in and retain the configured rate while desktop input is armed. Report measured results separately from proposed targets.
- Keep physical and virtual devices separate. Send neutral reports on disconnect, suspend and shutdown. Never guess the identity of an ambiguous controller.
- Do not install drivers, alter system security or change global device hiding without explicit user approval.
- Use listen-only pointer events on macOS. Keep CoreHID custom feedback distinct from standard game rumble and GameController support.
- Keep diagnostic probes separate from emulation. Do not record input or export device identifiers in diagnostic reports. Preserve source bytes during offline migration. Do not overwrite an existing migration destination or report.
- Keep the GUI focused on controls and actual device state. Use no decorative subtitles or explanatory headings in the interface. Preserve keyboard access, errors and visible focus.
- Implement the requested scope first. Keep unverified work distinct from completed acceptance criteria. Do not claim a build, hardware test, signature or release that did not occur.

## Writing rules: STE80

Use the supplied STE80 humanizer method for documentation, comments, commit messages and handoffs. It uses the structure of ASD-STE100 Issue 9 (2025) with a less restrictive vocabulary. Do not claim formal STE compliance.

1. Read the entire existing file. List facts, conditions, warnings, relationships and degrees of certainty before editing.
2. Remove AI writing habits (§1–§26): staged introductions, artificial contrasts, repeated closers, forced lists, unnecessary dashes, inflated claims, vague authority, decorative bold and headings, chatbot residue and repeated context. Keep meaningful contrasts and list items.
3. Apply STE80 structure (S1–S15). Use one idea per sentence, one action per step, active voice when the actor is known, simple tenses, plain verbs and consistent terms. Keep conditions before instructions. Aim for 20 words in instructions and 25 in descriptions. Split longer sentences when useful. Use numbered lists for procedures, and keep warnings before the actions they protect. Avoid semicolons and decorative dashes.
4. Preserve every fact, number, unit, name, date, degree of certainty and logical relationship. Do not invent actors or sources. Preserve code, commands, paths, URLs, identifiers, quoted text and error messages. Flag contradictions rather than resolving them by invention.
5. Check the final text against the original. Remove sentences that repeat nearby information. Report changed sections and relevant rule numbers in the handoff. State when the pass was partial.

Use the default humanize mode for prose. Use the light mode when the user asks for minimal changes. For procedures and safety notes, use stricter sentence structure and explicit warnings. For other languages, apply the same structure without translating the text unless requested. Keep the author's voice where the source has one.

OR\AND Write in ASD-STE100 Simplified Technical English: short sentences, simple present tense, active voice, one instruction per sentence.

## Interface rules

Use the supplied game-ui-ux and game-ui-frontend principles for the controller instrument. Group controls by their relationship to the selected device and routing task. Do not add taglines, decorative subtitles or repeated headings. Preserve explicit action labels, state, errors, control hints and accessibility names. Keep the native overlay compact and non-activating. Use color plus text or shape to distinguish players. Render acknowledged live state separately from a draft preview. Do not infer confirmed output from an input event. Controller navigation must operate only in its explicit context. Preserve a keyboard and mouse path for each essential action. Keep source identifiers and stored values independent of UI language.

## Acceptance records

Use [docs/manual-acceptance.ru.md](docs/manual-acceptance.ru.md) and [docs/acceptance.md](docs/acceptance.md) on native hosts. Copy [docs/acceptance-report.md](docs/acceptance-report.md) for each test run. Record the actual result and evidence before checking a roadmap item. Use Blocked or Open when an environment, permission or implementation is missing. Keep the [STE80 reference](docs/ste80.ru.md) with the manual guide.

Run `python3 scripts/release-readiness.py --require-ready` before a stable release. Review the actual acceptance evidence separately. Do not mark items just to pass the record gate.
