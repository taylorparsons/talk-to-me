# Customer Requests (append-only)

## CR-20260730-1432

### Metadata
- **Date:** 2026-07-30 14:32
- **Source:** chat

### Request (verbatim):
$git-workflow-automation remove any local path and secret before i make this public

## CR-20260730-1446

### Metadata
- **Date:** 2026-07-30 14:46
- **Source:** chat

### Request (verbatim):
add the docs/ to gitignore

## CR-20260730-1447

### Metadata
- **Date:** 2026-07-30 14:47
- **Source:** chat

### Request (verbatim):
add the .kiro to the gitignore

## CR-20260801-1127

### Metadata
- **Date:** 2026-08-01 11:27
- **Source:** chat

### Request (verbatim):
use superpowers to find the root cause and patch the code

## CR-20260801-1128

### Metadata
- **Date:** 2026-08-01 11:27
- **Source:** chat

### Request (verbatim):
approval of Recommended design: copy that canonical Python CLI into scripts/owl as a tracked executable, then verify ./scripts/owl context works and use it to capture this request. This keeps the repo self-contained; a symlink or wrapper to ~/.codex would break for other machines.

## CR-20260801-1159

### Metadata
- **Date:** 2026-08-01 11:59
- **Source:** chat

### Request (verbatim):
great check this in using the owl and push to remoted, with an update for the patch to the press-release.md and/or readme.md

## CR-20260802-1056

### Metadata
- **Date:** 2026-08-02 10:56
- **Source:** chat

### Request (verbatim):
the app crashed again

## CR-20260803-1141

### Metadata
- **Date:** 2026-08-03 11:41
- **Source:** chat

### Request (verbatim):
the UI is sub-optimal the contoller in the middle os the screen needs to me minimized into a pocket to the left with just the stop and to recaputure vertical space allowing the reader text rise up and show a larger viewing area.  Add a scroll bar to the read-along text and keep the highlight near the top as it reads and also let the user scroll ahead to see what is next.

## CR-20260803-1246

### Metadata
- **Date:** 2026-08-03 12:46
- **Source:** chat

### Request (verbatim):
missed in the design is the plus sign appears when the pocket is closed.  And when it is open it is minus sign.
when the user clicks play it the pocket will always close. When the user clicks on play it will auto collaps the pocket.
add a pause button so the user can change the speed in the middle without having to top and restart.  Also when pause is pressed it will open the pocket.

## CR-20260803-1301

### Metadata
- **Date:** 2026-08-03 13:01
- **Source:** chat

### Request (verbatim):
I missed one use action, when the user pastes in new content the pocket will open.

## CR-20260803-1302

### Metadata
- **Date:** 2026-08-03 13:02
- **Source:** chat

### Request (verbatim):
also the red button should only be red with playing is happening

## CR-20260803-1314

### Metadata
- **Date:** 2026-08-03 13:14
- **Source:** chat

### Request (verbatim):
only show this play stop button when the pocket is closed not when it is open

## CR-20260803-1406

### Metadata
- **Date:** 2026-08-03 14:06
- **Source:** chat

### Request (verbatim):
check in all changes and put to remote

## CR-20260804-0917

### Metadata
- **Date:** 2026-08-04 09:17
- **Source:** chat

### Request (verbatim):
the application with running the highlighted text is not alinged with what is being read.  For the text below I hear it it at 14, see the image for what is highlighted

## CR-20260804-0918

### Metadata
- **Date:** 2026-08-04 09:18
- **Source:** chat

### Request (verbatim):
note I pressed pause and re-start and perhaps this is what took it out of sync

## CR-20260804-0919

### Metadata
- **Date:** 2026-08-04 09:19
- **Source:** chat

### Request (verbatim):
actually I am testing again right now and it is not in sycn for normal play

## CR-20260804-0951

### Metadata
- **Date:** 2026-08-04 09:51
- **Source:** chat

### Request (verbatim):
checkin all changes and push to remote as a patch fix for the tracking bug

## CR-20260804-1014

### Metadata
- **Date:** 2026-08-04 10:14
- **Source:** chat

### Request (verbatim):
create a new feature that allows the use to select a section in the reader panel, to start at that position.  Is that possible?

## CR-20260804-1056

### Metadata
- **Date:** 2026-08-04 10:56
- **Source:** chat

### Request (verbatim):
The beginning of the selected sentence, it should confirm with the user that they want to move to this section. if yes do it if not it continues to read.

## CR-20260804-1058

### Metadata
- **Date:** 2026-08-04 10:58
- **Source:** chat

### Request (verbatim):
yes it should keep playing during the dialog

## CR-20260804-1211

### Metadata
- **Date:** 2026-08-04 12:11
- **Source:** chat

### Request (verbatim):
implement it

## CR-20260804-1255

### Metadata
- **Date:** 2026-08-04 12:55
- **Source:** chat

### Request (verbatim):
start piper right click using the extention does not start it

## CR-20260805-1033

### Metadata
- **Date:** 2026-08-05 10:33
- **Source:** chat

### Request (verbatim):
this text stops reading on it's own, why ?  Part 6: Caller-layer divergences (conversation.py → conversational_llm.rs)
Sources: CR-20260805-1017; D-20260805-1017.

Parts 1-5 audited the delegation library. This part audits the delegation caller, which Parts 1-5 treated as a thin adapter and did not read. It is not thin. Files compared:

Role	main	This branch
Delegation library	scripts/conversation/garudust_delegate.py, scripts/conversation/proton_controller.py	claire-runtime/claire/src/delegation.rs
Caller (this part)	docs/specs/20260706-reminders-lists/deploy/conversation.py::_async_handle_message	claire-runtime/claire/src/conversational_llm.rs::turn_with_context
The library comparison holds up: triggers, forcing directives, the one-bounded-retry shape, the refusal phrase list, session-key derivation, response validation, and the fail-safe envelope are all faithful. Every divergence below is in the caller.

6.1 Turn-end judges never run on a delegated turn — functional regression
On main, speech is assigned inside the delegated branch, and the turn-end classifier block (if speech: → J5 open-task, Pattern-B shadow, and the reminders/lists action judge) sits after the if/else. A mail turn is therefore still classified like any other turn.

On this branch, conversational_llm.rs:188 returns early on the delegated path, which makes the judge spawn at conversational_llm.rs:229 unreachable for those turns.

Observable effect: “Check my email — and remind me to answer Dave tomorrow” creates a reminder on main and silently creates nothing here. The same applies to J5 open-task capture on any mail turn.

This is the only item in Part 6 that is a straight regression against main rather than a design change, and it is the one worth a task.

Not a divergence: the maybe_confirm early return at conversational_llm.rs:124. main also returns from its confirm branch before reaching the classifier block, so both branches skip judges on a send-confirmation turn. That one is parity.

6.2 RAG runs before delegation, and its output is sent to garudust
main passes a hardcoded empty tuple () as memory_source_ids at its maybe_delegate call site — delegation is decided before any retrieval happens at all.

This branch does an embedding round-trip plus a vector search at conversational_llm.rs:133, ahead of maybe_delegate, and forwards the surviving hits at conversational_llm.rs:161-164. Two consequences:

Every mail turn pays embedding + search latency that main never paid, on a path where the reply is not going to use the result.
The garudust prompt carries provenance IDs main deliberately kept out. T-1470 exists because that prompt overflowed an 8192-token context window; adding bytes main never sent is a live concern, not a theoretical one.
Neither is wrong by construction — forwarding provenance IDs was arguably the intent of the parameter — but it is a design change presented in Parts 1-5 as a faithful port, and it moves in the opposite direction from T-1470.

6.3 device_id is hardcoded, narrowing two isolation boundaries
conversational_llm.rs:108 sets device_id = Some("p10s") for every turn. main passes user_input.device_id, which is None for text/chat turns by HA’s own design — so on main a devui turn derives the session key claire:<conv>:nodevice and a voice turn derives claire:<conv>:<real-device>. Here every surface collapses into one device bucket.

Nothing is currently broken by this, because the value is applied consistently on both the write and read side. What it removes is isolation. Two stores key on (conversation_id, device_id):

scripts/proton_mail/broker.py:127 — _ordinal_lists, the “read the first email” ordinal cache.
scripts/proton_mail/broker.py:28 — ApprovalController._pending, the pending-draft map that the "yes send it" gate checks.
On main, a draft prepared during a devui turn was not confirmable from a voice turn. On this branch it is. That is a real narrowing of the write-path safety envelope, even though the exact-phrase gate, the 120-second TTL, and the re-hash-before-send check all still apply.

6.4 continue_conversation has no port — untested change on the send path
main sets result.continue_conversation = True on both the confirm branch and the delegated branch. That is what keeps the mic open so the user can say "yes send it" inside the draft’s 120-second TTL without issuing a wake word first — the readback line literally instructs them to do exactly that.

This branch returns TurnDirective::NoChange on both paths. At claire-runtime/claire/src/audio.rs:1521, NoChange takes the destructive prepare_own_playback path, which closes the patient-listen session (the pinned T-912 contract); T-1440b then reopens it with post-reply grace.

The end state may well be equivalent. But it is reached by a different mechanism with a different guarantee, and there is no test anywhere covering “draft readback → user says ‘yes send it’ without re-waking → send succeeds”. Until such a test runs live, treat send-path parity as unverified, not confirmed — Part 3’s diagrams currently assert it.

6.5 Non-finding: last_turn_status is better than main, not worse
Worth recording so a future reader does not “fix” it back. conversational_llm.rs:298’s classify_reply_status emits "ok" / "empty" / "refused". main writes only "ok" / "failed" — its delegated branch sets _garudust_previous_status[conv_id] = "ok" unconditionally, regardless of what the reply looked like.

Consequence: main’s own "try again" retry trigger (route_trigger’s retry arm, which requires a previous status in {refused, empty, failed}) can never fire after a refusal-shaped delegated reply. On this branch it can. That is a genuine improvement the port made, apparently incidentally.

Its one flaw: the last_turn_status map is never evicted, while ConversationActor’s conversation history is LRU-bounded — so a conversation evicted from history keeps its status entry forever. Bounded growth, low priority, but it should follow the same eviction policy.

## CR-20260805-1045

### Metadata
- **Date:** 2026-08-05 10:45
- **Source:** chat

### Request (verbatim):
compare the current code to the previous to see if the last changed caused it

## CR-20260805-1050

### Metadata
- **Date:** 2026-08-05 10:50
- **Source:** chat

### Request (verbatim):
add logging so we can capture it the next time it happens, relaunch the app when the logging is working

## CR-20260805-1153

### Metadata
- **Date:** 2026-08-05 11:53
- **Source:** chat

### Request (verbatim):
build it

## CR-20260806-0915

### Metadata
- **Date:** 2026-08-06 09:15
- **Source:** chat

### Request (verbatim):
pick up from codex and I explicitly approve replacing /Users/taylorparsons/.local/bin/piper-tts-reader and restarting its LaunchAgent

## CR-20260810-1335

### Metadata
- **Date:** 2026-08-10 13:35
- **Source:** chat

### Request (verbatim):
add md down file on how to manually add more voices from hg

## CR-20260813-1101

### Metadata
- **Date:** 2026-08-13 11:01
- **Source:** chat

### Request (verbatim):
yes apply the fix, I will kill the app now

## CR-20260813-1109

### Metadata
- **Date:** 2026-08-13 11:09
- **Source:** chat

### Request (verbatim):
install and restart it

## CR-20260813-1125

### Metadata
- **Date:** 2026-08-13 11:25
- **Source:** chat

### Request (verbatim):
implement the change and deploy

## CR-20260813-1218

### Metadata
- **Date:** 2026-08-13 12:18
- **Source:** chat

### Request (verbatim):
it works check it in, push to remote create a patch release note

## CR-20260813-1323

### Metadata
- **Date:** 2026-08-13 13:23
- **Source:** chat

### Request (verbatim):
enable file based logging to capture where this happens againt with the context needed to see the issue and fix later

## CR-20260814-0736

### Metadata
- **Date:** 2026-08-14 07:36
- **Source:** chat

### Request (verbatim):
draft a release for this update

## CR-20260830-1104

### Metadata
- **Date:** 2026-08-30 11:04
- **Source:** chat

### Request (verbatim):
update the notes.md with what has been tried

## CR-20260830-1112

### Metadata
- **Date:** 2026-08-30 11:12
- **Source:** chat

### Request (verbatim):
yes use this to correct it

## CR-20260830-1148

### Metadata
- **Date:** 2026-08-30 11:48
- **Source:** chat

### Request (verbatim):
merge and deploy
